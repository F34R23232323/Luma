<script lang="ts">
  import { onMount } from 'svelte';
  import QRCode from 'qrcode';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import { api, date, relative, type User, type Media } from './types';
  import { createPasskey } from './passkeys';
  let { user, toast }: { user: User; toast: (v: string) => void } = $props();
  type Key = { id: string; name: string; created_at: string; last_used_at: string | null };
  type Token = Key & {
    scopes: string[];
    expires_at: string;
    revoked_at: string | null;
    rate_limit: number;
  };
  let mfa = $state({ enabled: false, recovery_codes_remaining: 0 }),
    passkeys = $state<Key[]>([]),
    tokens = $state<Token[]>([]),
    scopes = $state<string[]>([]);
  let history = $state<
    { id: number; method: string; success: boolean; agent: string; created_at: string }[]
  >([]);
  let profile = $state({ name: '', username: '', bio: '', avatar_image: null as string | null });
  let avatars = $state<Media[]>([]);
  let avatarSearch = $state('');
  async function loadAvatars() {
    if (!user.permissions.some((p) => p === '*' || p === 'library')) return;
    try {
      avatars = (
        await api<{ images: Media[] }>(`/images?limit=20&q=${encodeURIComponent(avatarSearch)}`)
      ).images;
    } catch (e) {
      error = (e as Error).message;
    }
  }
  let oidc = $state({ configured: false, linked: false });
  let loaded = $state(false),
    busy = $state(false),
    error = $state(''),
    modal = $state(''),
    password = $state(''),
    code = $state(''),
    name = $state('');
  let secret = $state(''),
    qr = $state(''),
    recovery = $state<string[]>([]),
    rawToken = $state(''),
    selected = $state<string[]>(['images:read', 'upload']);
  let expires = $state(90),
    rate = $state(60),
    confirmation = $state('');
  async function load() {
    try {
      const [a, b, c, d, e, f] = await Promise.all([
        api<typeof mfa>('/auth/mfa'),
        api<Key[]>('/auth/passkeys'),
        api<{ tokens: Token[]; scopes: string[] }>('/account/tokens'),
        api<typeof history>('/account/history'),
        api<typeof profile>('/account/profile'),
        api<typeof oidc>('/auth/oidc')
      ]);
      mfa = a;
      passkeys = b;
      tokens = c.tokens;
      scopes = c.scopes;
      history = d;
      profile = { ...e, username: e.username || '' };
      oidc = f;
      loaded = true;
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(load);
  function open(value: string) {
    modal = value;
    if (value === 'profile') loadAvatars();
    password = '';
    code = '';
    error = '';
    name = '';
    confirmation = '';
    rawToken = '';
    secret = '';
    qr = '';
    recovery = [];
  }
  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      toast('Copied to clipboard');
    } catch {
      toast('Clipboard is unavailable. Select and copy the displayed text.');
    }
  }
  async function submit() {
    busy = true;
    error = '';
    try {
      if (modal === 'enable') {
        const result = await api<{ secret: string; uri: string }>('/auth/mfa/begin', 'POST', {
          password
        });
        secret = result.secret;
        qr = await QRCode.toDataURL(result.uri, { width: 224, margin: 2 });
        modal = 'confirm';
        return;
      }
      if (modal === 'confirm') {
        const result = await api<{ recovery_codes: string[] }>('/auth/mfa/confirm', 'POST', {
          code
        });
        recovery = result.recovery_codes;
        modal = 'codes';
        await load();
        return;
      }
      if (modal === 'disable') await api('/auth/mfa', 'DELETE', { password, code });
      if (modal === 'regenerate') {
        const result = await api<{ recovery_codes: string[] }>('/auth/mfa/recovery', 'POST', {
          password,
          code
        });
        recovery = result.recovery_codes;
        modal = 'codes';
        await load();
        return;
      }
      if (modal === 'passkey') await createPasskey(name, password);
      if (modal === 'token') {
        const result = await api<{ token: string }>('/account/tokens', 'POST', {
          name,
          password,
          scopes: selected,
          expires_days: expires,
          rate_limit: rate
        });
        rawToken = result.token;
        modal = 'token-created';
        await load();
        return;
      }
      if (modal === 'profile') {
        await api('/account/profile', 'PATCH', {
          ...profile,
          avatar_image: profile.avatar_image || null
        });
        location.reload();
        return;
      }
      if (modal === 'oidc') {
        const result = await api<{ url: string }>('/auth/oidc/link', 'POST', { password });
        location.assign(result.url);
        return;
      }
      if (modal === 'delete') {
        await api('/account', 'DELETE', { password, code, confirmation });
        location.assign('/');
        return;
      }
      modal = '';
      password = '';
      code = '';
      toast('Account security updated');
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function revoke(kind: 'passkeys' | 'tokens', id: string) {
    try {
      await api(kind === 'passkeys' ? `/auth/passkeys/${id}` : `/account/tokens/${id}`, 'DELETE');
      await load();
      toast(kind === 'passkeys' ? 'Passkey removed' : 'Token revoked');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function downloadExport() {
    busy = true;
    try {
      const data = await api('/account/export');
      const url = URL.createObjectURL(
        new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' })
      );
      const a = document.createElement('a');
      a.href = url;
      a.download = 'luma-account-export.json';
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      toast('Account export downloaded');
    } catch (e) {
      toast((e as Error).message);
    } finally {
      busy = false;
    }
  }
  async function downloadImages() {
    busy = true;
    try {
      const response = await fetch('/api/v1/account/archive');
      if (!response.ok) throw new Error((await response.json()).error);
      const url = URL.createObjectURL(await response.blob());
      const a = document.createElement('a');
      a.href = url;
      a.download = 'luma-library.zip';
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 30000);
      toast('Library archive downloaded');
    } catch (e) {
      toast((e as Error).message);
    } finally {
      busy = false;
    }
  }
  const titles: Record<string, string> = {
    enable: 'Add a second layer',
    confirm: 'Connect your authenticator',
    codes: 'Keep these recovery codes safe',
    disable: 'Turn off two-factor authentication',
    regenerate: 'Replace your recovery codes',
    passkey: 'A simpler, safer sign-in',
    token: 'Create a scoped API token',
    'token-created': 'Your token is ready',
    profile: 'Make this space yours',
    delete: 'Permanently delete your account',
    oidc: 'Link your identity provider'
  };
</script>

{#if !loaded}<div class="inline-error" role="status">
    {error || 'Loading account security…'}
  </div>{:else}
  <div class="security-block">
    <div class="setting-row">
      <div>
        <h4>Profile</h4>
        <p>Your name, username, biography and library avatar.</p>
      </div>
      <button class="button" onclick={() => open('profile')}>
        <Icon name="brush" />Edit profile
      </button>
    </div>
    <div class="setting-row">
      <div>
        <h4>
          Two-factor authentication <span class="status-pill" class:secure={mfa.enabled}>
            {mfa.enabled ? 'Enabled' : 'Not enabled'}
          </span>
        </h4>
        <p>
          {mfa.enabled
            ? `${mfa.recovery_codes_remaining} recovery codes available. Codes can only be used once.`
            : 'Require an authenticator code in addition to your password.'}
        </p>
      </div>
      <button class="button" onclick={() => open(mfa.enabled ? 'disable' : 'enable')}>
        {mfa.enabled ? 'Turn off' : 'Set up authenticator'}
      </button>
    </div>
    {#if mfa.enabled}<button class="text-button" onclick={() => open('regenerate')}>
        Generate new recovery codes
      </button>{/if}
    <div class="setting-row">
      <div>
        <h4>Passkeys</h4>
        <p>Use your device’s fingerprint, face recognition or security key.</p>
      </div>
      <button class="button" onclick={() => open('passkey')}>
        <Icon name="plus" />Add passkey
      </button>
    </div>
    {#each passkeys as key}<div class="credential-row">
        <Icon name="key" />
        <div>
          <strong>{key.name}</strong><small>
            {key.last_used_at
              ? `Last used ${relative(key.last_used_at)}`
              : `Added ${date(key.created_at)}`}
          </small>
        </div>
        <button class="text-button danger-text" onclick={() => revoke('passkeys', key.id)}>
          Remove
        </button>
      </div>{/each}
    {#if !passkeys.length}<p class="security-empty">No passkeys registered yet.</p>{/if}
    {#if oidc.configured}<div class="setting-row">
        <div>
          <h4>Single sign-on</h4>
          <p>
            {oidc.linked
              ? 'Your identity provider is linked to this account.'
              : 'Link your existing account before using your identity provider to sign in.'}
          </p>
        </div>
        {#if !oidc.linked}<button class="button" onclick={() => open('oidc')}>
            Link provider
          </button>{:else}<span class="status-pill secure">Linked</span>{/if}
      </div>{/if}
    <div class="setting-row">
      <div>
        <h4>Personal API tokens</h4>
        <p>Grant specific permissions with expiration and an independent rate limit.</p>
      </div>
      <button class="button" onclick={() => open('token')}><Icon name="plus" />Create token</button>
    </div>
    {#each tokens.filter((t) => !t.revoked_at) as t}<div class="credential-row">
        <Icon name="code" />
        <div>
          <strong>{t.name}</strong><small>
            {t.scopes.join(' · ')}<br />Expires {date(t.expires_at)} · {t.rate_limit} requests/min
          </small>
        </div>
        <button class="text-button danger-text" onclick={() => revoke('tokens', t.id)}>
          Revoke
        </button>
      </div>{/each}
    {#if !tokens.some((t) => !t.revoked_at)}<p class="security-empty">
        No active personal tokens. ShareX profiles have their own upload-only tokens.
      </p>{/if}
    <details class="security-history">
      <summary>
        Login history <span>{history.length} recent attempts</span>
      </summary>{#each history as item}<div class="credential-row">
          <Icon name={item.success ? 'check' : 'shield'} />
          <div>
            <strong>{item.method} · {item.success ? 'Successful' : 'Unsuccessful'}</strong><small>
              {item.agent} · {date(item.created_at)}
            </small>
          </div>
        </div>{/each}
    </details>
    {#if user.permissions.some((p) => p === '*' || p === 'library')}<div class="setting-row">
        <div>
          <h4>Your image files</h4>
          <p>
            Export active images and their metadata as ZIP. Up to 500 images / 512 MB; export larger
            libraries folder by folder.
          </p>
        </div>
        <button class="button" disabled={busy} onclick={downloadImages}>
          <Icon name="download" />Download images
        </button>
      </div>{/if}
    <div class="setting-row">
      <div>
        <h4>Your account data</h4>
        <p>Download your profile, image metadata, organization and activity as JSON.</p>
      </div>
      <button class="button" disabled={busy} onclick={downloadExport}>
        <Icon name="download" />Export data
      </button>
    </div>
    <div class="setting-row">
      <div>
        <h4>Delete account</h4>
        <p>Permanently remove your account, image records and sharing access.</p>
      </div>
      <button class="button danger-outline" onclick={() => open('delete')}>Delete account</button>
    </div>
  </div>
{/if}

{#if modal}<Modal
    title={titles[modal]}
    subtitle={modal === 'delete'
      ? 'This cannot be undone. Export your data before continuing.'
      : modal === 'token'
        ? 'Tokens can access only their selected resources. They cannot manage accounts or administration.'
        : undefined}
    close={() => {
      modal = '';
      password = '';
      secret = '';
      rawToken = '';
      recovery = [];
    }}
  >
    {#if modal === 'codes'}<p class="security-note">
        Store these codes in your password manager. Each works once if you lose your authenticator.
        They won’t be shown again.
      </p>
      <div class="recovery-codes">
        {#each recovery as item}<code>{item}</code>{/each}
      </div>
      <button class="button full" onclick={() => copy(recovery.join('\n'))}>
        <Icon name="copy" />Copy recovery codes
      </button><button
        class="button primary full"
        onclick={() => {
          modal = '';
          recovery = [];
        }}
      >
        I saved my codes
      </button>
    {:else if modal === 'token-created'}<p class="security-note">
        Save this token now. Only its hash is retained, so it cannot be retrieved later.
      </p>
      <textarea readonly aria-label="New API token" class="secret-field" value={rawToken}
      ></textarea><button class="button primary full" onclick={() => copy(rawToken)}>
        <Icon name="copy" />Copy token
      </button>
    {:else}<form
        onsubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        {#if modal === 'confirm'}<p class="security-note">
            Scan this QR code with your authenticator, then enter its six-digit code.
          </p>
          <img class="auth-qr" src={qr} alt="Authenticator setup QR code" /><label>
            Setup secret<input readonly value={secret} />
          </label>{/if}
        {#if modal === 'passkey' || modal === 'token'}<label>
            {modal === 'passkey' ? 'Passkey name' : 'Token name'}<input
              required
              maxlength="80"
              bind:value={name}
              placeholder={modal === 'passkey' ? 'My laptop' : 'Automation script'}
            />
          </label>{/if}
        {#if modal === 'token'}<fieldset class="scope-picker">
            <legend>Allowed operations</legend>{#each scopes as scope}<label>
                <input type="checkbox" value={scope} bind:group={selected} /><span>{scope}</span>
              </label>{/each}
          </fieldset>
          <div class="field-pair">
            <label>
              Expires in days<input type="number" min="1" max="365" required bind:value={expires} />
            </label><label>
              Requests per minute<input
                type="number"
                min="1"
                max="1000"
                required
                bind:value={rate}
              />
            </label>
          </div>{/if}
        {#if modal === 'profile'}<label>
            Display name<input required maxlength="80" bind:value={profile.name} />
          </label><label>
            Username<input
              minlength="3"
              maxlength="32"
              pattern="[A-Za-z0-9_-]+"
              bind:value={profile.username}
            />
          </label><label>
            Bio<textarea maxlength="1000" bind:value={profile.bio}></textarea>
          </label>
          <fieldset class="avatar-picker">
            <legend>Profile picture</legend>
            <div class="avatar-search">
              <input
                aria-label="Find profile picture"
                placeholder="Search your library"
                bind:value={avatarSearch}
              /><button class="button small" type="button" onclick={loadAvatars}>Search</button>
            </div>
            <div>
              <button
                type="button"
                class:chosen={!profile.avatar_image}
                aria-pressed={!profile.avatar_image}
                onclick={() => (profile.avatar_image = null)}
              >
                Initials
              </button>{#each avatars as image}<button
                  type="button"
                  class:chosen={profile.avatar_image === image.id}
                  aria-label={`Use ${image.title} as profile picture`}
                  aria-pressed={profile.avatar_image === image.id}
                  onclick={() => (profile.avatar_image = image.id)}
                >
                  <img src={`/t/${image.id}.webp`} alt="" loading="lazy" />
                </button>{/each}
            </div>
          </fieldset>{/if}
        {#if !['confirm', 'profile'].includes(modal)}<label>
            Current password<input
              type="password"
              required
              maxlength="128"
              autocomplete="current-password"
              bind:value={password}
            />
          </label>{/if}
        {#if modal === 'confirm' || ['disable', 'regenerate'].includes(modal) || (modal === 'delete' && mfa.enabled)}<label>
            Authentication or recovery code<input
              required
              autocomplete="one-time-code"
              bind:value={code}
            />
          </label>{/if}
        {#if modal === 'delete'}<label>
            Type {user.email} to confirm<input
              required
              autocomplete="off"
              bind:value={confirmation}
            />
          </label>{/if}
        {#if error}<div class="inline-error" role="alert">{error}</div>{/if}
        <div class="modal-actions">
          <button type="button" class="button" onclick={() => (modal = '')}>Cancel</button><button
            class="button primary"
            class:destructive={modal === 'delete'}
            disabled={busy}
          >
            {busy
              ? 'One moment…'
              : modal === 'confirm'
                ? 'Verify authenticator'
                : modal === 'delete'
                  ? 'Delete my account'
                  : modal === 'profile'
                    ? 'Save profile'
                    : 'Continue'}
          </button>
        </div>
      </form>{/if}
  </Modal>{/if}

<style>
  .avatar-picker {
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: 12px;
    margin: 20px 0;
  }
  .avatar-picker legend {
    font-size: 13px;
    padding: 0 6px;
  }
  .avatar-picker > div:last-child {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 8px;
    margin-top: 12px;
  }
  .avatar-picker > div:last-child button {
    aspect-ratio: 1;
    border: 2px solid transparent;
    border-radius: 9px;
    overflow: hidden;
    background: var(--surface);
    color: var(--muted);
    font-size: 11px;
    padding: 0;
  }
  .avatar-picker img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .avatar-picker > div:last-child button.chosen {
    border-color: var(--accent-ink, var(--accent));
  }
  .avatar-search {
    display: flex;
    gap: 8px;
  }
  .avatar-search input {
    min-width: 0;
    flex: 1;
  }

  .security-block {
    margin-top: 20px;
  }
  .security-block .setting-row {
    border-top: 1px solid var(--line-soft);
  }
  .setting-row h4 .status-pill {
    margin-left: 8px;
    font-size: 0.65rem;
  }
  .secure {
    color: #a6d3ba;
    background: #80c6a016;
  }
  .credential-row {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 15px 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .credential-row > div {
    flex: 1;
    min-width: 0;
  }
  .credential-row strong {
    font-weight: 500;
    font-size: 0.85rem;
  }
  .credential-row small {
    display: block;
    color: var(--faint);
    font-size: 0.75rem;
    line-height: 1.7;
    overflow-wrap: anywhere;
    margin-top: 5px;
  }
  .credential-row :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .security-empty,
  .security-note {
    color: var(--muted);
    line-height: 1.7;
    font-size: 0.875rem;
    margin-bottom: 18px;
  }
  .security-history {
    margin: 28px 0;
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 18px;
  }
  .security-history summary {
    cursor: pointer;
    font-size: 0.875rem;
  }
  .security-history summary span {
    color: var(--faint);
    float: right;
    font-size: 0.75rem;
  }
  .auth-qr {
    display: block;
    background: white;
    margin: 20px auto;
    border-radius: 12px;
    width: 224px;
    max-width: 100%;
  }
  .recovery-codes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-bottom: 20px;
  }
  .recovery-codes code {
    font-size: 0.75rem;
    background: var(--surface);
    padding: 10px;
    border: 1px solid var(--line);
    border-radius: 6px;
    text-align: center;
  }
  .full {
    margin-top: 12px;
  }
  .secret-field {
    font: 0.8rem monospace;
    min-height: 90px;
    word-break: break-all;
  }
  .scope-picker {
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 15px;
    margin: 20px 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .scope-picker legend {
    font-size: 0.8rem;
    color: var(--muted);
    padding: 0 5px;
  }
  .scope-picker label {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 0.75rem;
  }
  .scope-picker input {
    width: 16px;
    height: 16px;
    accent-color: var(--accent-ink, var(--accent));
  }
  .field-pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .danger-outline {
    color: #ec9b9b;
    border-color: #a6494966;
  }
  .destructive {
    background: #b94353;
    color: white;
  }
  @media (max-width: 500px) {
    .recovery-codes,
    .scope-picker {
      grid-template-columns: 1fr;
    }
    .security-history summary span {
      float: none;
      display: block;
      margin-top: 6px;
    }
    .setting-row {
      gap: 16px;
      flex-wrap: wrap;
    }
  }
</style>
