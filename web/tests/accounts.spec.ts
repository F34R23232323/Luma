import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync(path.resolve('../.data/test-account.json'), 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
function code(secret: string, step = Math.floor(Date.now() / 30000)) {
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  let bits = '';
  for (const c of secret) bits += alphabet.indexOf(c).toString(2).padStart(5, '0');
  const bytes = Buffer.from((bits.match(/.{8}/g) || []).map((b) => parseInt(b, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(step));
  const h = crypto.createHmac('sha1', bytes).update(counter).digest();
  return ((h.readUInt32BE(h[19] & 15) & 0x7fffffff) % 1000000).toString().padStart(6, '0');
}
test('authenticator enrollment and recovery-code sign-in use the actual account flow', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Browser security',
    email: `mfa-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  const created = await request.post('/api/v1/admin/users', {
    headers: { Origin: origin },
    data: creds
  });
  expect(created.ok()).toBeTruthy();
  const { id } = await created.json();
  try {
    await page.goto('/');
    await page.getByLabel('Email address').fill(creds.email);
    await page.getByLabel('Password', { exact: true }).fill(creds.password);
    await page.getByRole('button', { name: 'Sign in to your space' }).click();
    await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
    await page.keyboard.press('Control+k');
    await page.getByRole('dialog').getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'Account', exact: true }).click();
    await page.getByRole('button', { name: 'Set up authenticator', exact: true }).click();
    await page.getByRole('dialog').getByLabel('Current password').fill(creds.password);
    await page.getByRole('dialog').getByRole('button', { name: 'Continue', exact: true }).click();
    await expect(page.getByAltText('Authenticator setup QR code')).toBeVisible();
    const secret = await page.getByLabel('Setup secret').inputValue();
    await page
      .getByLabel('Authentication or recovery code')
      .fill(code(secret, Math.floor(Date.now() / 30000) - 1));
    await page.getByRole('button', { name: 'Verify authenticator' }).click();
    await expect(
      page.getByRole('heading', { name: 'Keep these recovery codes safe' })
    ).toBeVisible();
    const recovery = await page.locator('.recovery-codes code').allTextContents();
    expect(recovery).toHaveLength(10);
    await page.getByRole('button', { name: 'I saved my codes' }).click();
    await page.getByRole('button', { name: 'Sign out', exact: true }).first().click();
    await page.getByLabel('Email address').fill(creds.email);
    await page.getByLabel('Password', { exact: true }).fill(creds.password);
    await page.getByRole('button', { name: 'Sign in to your space' }).click();
    await expect(page.getByRole('heading', { name: 'One more layer.' })).toBeVisible();
    await page.getByLabel('Authentication code', { exact: true }).fill(recovery[0]);
    await page.getByRole('button', { name: 'Verify and sign in' }).click();
    await expect(page.getByRole('heading', { name: 'Make it personal.' })).toBeVisible();
    expect((await (await page.request.get('/api/v1/auth/me')).json()).id).toBe(id);
  } finally {
    await request.patch('/api/v1/admin/users/' + id, {
      headers: { Origin: origin },
      data: { disabled: true }
    });
  }
});
test('passkey registration and passwordless authentication validate a browser authenticator', async ({
  page,
  request,
  context
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Browser passkey',
    email: `passkey-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  const created = await request.post('/api/v1/admin/users', {
    headers: { Origin: origin },
    data: creds
  });
  expect(created.ok()).toBeTruthy();
  const { id } = await created.json();
  const cdp = await context.newCDPSession(page);
  await cdp.send('WebAuthn.enable');
  await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: {
      protocol: 'ctap2',
      transport: 'internal',
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true
    }
  });
  try {
    await page.goto('/');
    await page.getByLabel('Email address').fill(creds.email);
    await page.getByLabel('Password', { exact: true }).fill(creds.password);
    await page.getByRole('button', { name: 'Sign in to your space' }).click();
    await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
    await page.keyboard.press('Control+k');
    await page.getByRole('dialog').getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'Account', exact: true }).click();
    await page.getByRole('button', { name: 'Add passkey', exact: true }).click();
    await page.getByLabel('Passkey name').fill('Chromium authenticator');
    await page.getByRole('dialog').getByLabel('Current password').fill(creds.password);
    await page.getByRole('dialog').getByRole('button', { name: 'Continue', exact: true }).click();
    await expect(page.getByText('Chromium authenticator', { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Sign out', exact: true }).first().click();
    await page.getByLabel('Email address').fill(creds.email);
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
    await expect(page.getByRole('heading', { name: 'Make it personal.' })).toBeVisible();
    const me = await page.request.get('/api/v1/auth/me');
    expect((await me.json()).id).toBe(id);
  } finally {
    await cdp.send('WebAuthn.disable');
    await request.patch('/api/v1/admin/users/' + id, {
      headers: { Origin: origin },
      data: { disabled: true }
    });
  }
});

test('OIDC links explicitly, rejects an invalid nonce, and signs in the linked account', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Browser OIDC',
    email: `oidc-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  const created = await request.post('/api/v1/admin/users', {
    headers: { Origin: origin },
    data: creds
  });
  expect(created.ok()).toBeTruthy();
  const { id } = await created.json();
  const subject = crypto.randomBytes(16).toString('hex');
  // Docker resolves `oidc`; the host browser reaches the same fixture through its published port.
  await page.route('**/api/v1/auth/oidc/start', async (route) => {
    const response = await route.fetch({ maxRedirects: 0 });
    const headers = response.headers();
    if (headers.location)
      headers.location = headers.location.replace('http://oidc:13003', 'http://localhost:13003');
    await route.fulfill({ response, headers });
  });
  await page.route('http://oidc:13003/**', async (route) => {
    const response = await route.fetch({
      url: route.request().url().replace('http://oidc:13003', 'http://localhost:13003'),
      maxRedirects: 0
    });
    await route.fulfill({ response });
  });
  async function authorize(mode = 'valid') {
    await expect(page.getByRole('heading', { name: 'Test identity provider' })).toBeVisible();
    await page.getByLabel('Email', { exact: true }).fill(creds.email);
    await page.getByLabel('Subject', { exact: true }).fill(subject);
    await page.getByRole('combobox', { name: 'Response' }).selectOption(mode);
    await page.getByRole('button', { name: 'Authorize test identity' }).click();
  }
  try {
    await page.goto('/');
    await page.getByLabel('Email address').fill(creds.email);
    await page.getByLabel('Password', { exact: true }).fill(creds.password);
    await page.getByRole('button', { name: 'Sign in to your space' }).click();
    await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
    await page.keyboard.press('Control+k');
    await page.getByRole('dialog').getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'Account', exact: true }).click();
    await page.getByRole('button', { name: 'Link provider', exact: true }).click();
    await page.getByRole('dialog').getByLabel('Current password').fill(creds.password);
    await page.getByRole('dialog').getByRole('button', { name: 'Continue', exact: true }).click();
    await authorize();
    await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
    expect((await (await page.request.get('/api/v1/auth/me')).json()).id).toBe(id);
    await page.request.post('/api/v1/auth/logout', { headers: { Origin: origin } });
    await page.goto('/');
    await page.getByRole('link', { name: 'Continue with single sign-on' }).click();
    const callback = page.waitForResponse((r) => r.url().includes('/api/v1/auth/oidc/callback'));
    await authorize('bad-nonce');
    expect((await callback).status()).toBe(401);
    expect((await page.request.get('/api/v1/auth/me')).status()).toBe(401);
    await page.goto('/');
    await page.getByRole('link', { name: 'Continue with single sign-on' }).click();
    await authorize();
    await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
    expect((await (await page.request.get('/api/v1/auth/me')).json()).id).toBe(id);
  } finally {
    await request.patch('/api/v1/admin/users/' + id, {
      headers: { Origin: origin },
      data: { disabled: true }
    });
  }
});
