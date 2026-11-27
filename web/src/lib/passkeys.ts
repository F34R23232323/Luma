import { api } from './types';

type WireOptions = {
  publicKey: Record<string, unknown> & {
    challenge: string;
    user?: { id: string; name: string; displayName: string };
    excludeCredentials?: { id: string; type: 'public-key' }[];
    allowCredentials?: { id: string; type: 'public-key' }[];
  };
};
function decode(value: string): ArrayBuffer {
  const bytes = Uint8Array.from(atob(value.replace(/-/g, '+').replace(/_/g, '/')), (c) =>
    c.charCodeAt(0)
  );
  return bytes.buffer;
}
function encode(value: ArrayBuffer): string {
  return btoa(String.fromCharCode(...new Uint8Array(value)))
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');
}
function serialize(credential: PublicKeyCredential) {
  const response = credential.response;
  const data: Record<string, unknown> = { clientDataJSON: encode(response.clientDataJSON) };
  if (response instanceof AuthenticatorAttestationResponse) {
    data.attestationObject = encode(response.attestationObject);
    data.transports = response.getTransports();
  } else if (response instanceof AuthenticatorAssertionResponse) {
    data.authenticatorData = encode(response.authenticatorData);
    data.signature = encode(response.signature);
    data.userHandle = response.userHandle ? encode(response.userHandle) : null;
  }
  return {
    id: credential.id,
    rawId: encode(credential.rawId),
    type: credential.type,
    response: data,
    extensions: credential.getClientExtensionResults()
  };
}
export function passkeysAvailable() {
  return window.isSecureContext && !!window.PublicKeyCredential;
}
export async function createPasskey(name: string, password: string) {
  if (!passkeysAvailable())
    throw new Error('Passkeys require HTTPS or localhost and a supported browser.');
  const data = await api<{ challenge_id: string; options: WireOptions }>(
    '/auth/passkeys/register/start',
    'POST',
    { name, password }
  );
  const wire = data.options.publicKey;
  const options = {
    ...wire,
    challenge: decode(wire.challenge),
    user: { ...wire.user!, id: decode(wire.user!.id) },
    excludeCredentials: wire.excludeCredentials?.map((c) => ({ ...c, id: decode(c.id) }))
  } as PublicKeyCredentialCreationOptions;
  const credential = (await navigator.credentials.create({
    publicKey: options
  })) as PublicKeyCredential | null;
  if (!credential) throw new Error('Passkey creation was cancelled.');
  await api('/auth/passkeys/register/finish', 'POST', {
    challenge_id: data.challenge_id,
    credential: serialize(credential)
  });
}
export async function signInWithPasskey(email: string) {
  if (!passkeysAvailable())
    throw new Error('Passkeys require HTTPS or localhost and a supported browser.');
  const data = await api<{ challenge_id: string; options: WireOptions }>(
    '/auth/passkeys/login/start',
    'POST',
    { email }
  );
  const wire = data.options.publicKey;
  const options = {
    ...wire,
    challenge: decode(wire.challenge),
    allowCredentials: wire.allowCredentials?.map((c) => ({ ...c, id: decode(c.id) }))
  } as PublicKeyCredentialRequestOptions;
  const credential = (await navigator.credentials.get({
    publicKey: options
  })) as PublicKeyCredential | null;
  if (!credential) throw new Error('Passkey sign-in was cancelled.');
  await api('/auth/passkeys/login/finish', 'POST', {
    challenge_id: data.challenge_id,
    credential: serialize(credential)
  });
}
