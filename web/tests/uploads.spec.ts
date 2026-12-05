import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
import { deflateSync } from 'node:zlib';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
function png() {
  function chunk(type: string, body: Buffer) {
    const data = Buffer.concat([Buffer.from(type), body]);
    let crc = 0xffffffff;
    for (const b of data) {
      crc ^= b;
      for (let bit = 0; bit < 8; bit++) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
    }
    const head = Buffer.alloc(4),
      tail = Buffer.alloc(4);
    head.writeUInt32BE(body.length);
    tail.writeUInt32BE((crc ^ 0xffffffff) >>> 0);
    return Buffer.concat([head, data, tail]);
  }
  const width = 850,
    height = 700,
    header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 2;
  const rows = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) crypto.randomFillSync(rows, y * (width * 3 + 1) + 1, width * 3);
  return Buffer.concat([
    Buffer.from('89504e470d0a1a0a', 'hex'),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(rows)),
    chunk('IEND', Buffer.alloc(0))
  ]);
}
test('upload survives a page refresh and resumes without retransmitting its committed chunk', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Upload browser',
    email: `upload-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  const created = await request.post('/api/v1/admin/users', {
    headers: { Origin: origin },
    data: creds
  });
  expect(created.ok()).toBeTruthy();
  const { id } = await created.json();
  const fileData = png();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.goto('/');
    await page.getByLabel('Email address').fill(creds.email);
    await page.getByLabel('Password', { exact: true }).fill(creds.password);
    await page.getByRole('button', { name: 'Sign in to your space' }).click();
    await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
    await page.keyboard.press('u');
    await page
      .getByLabel('Choose images, videos, audio, PDFs or ZIP archives')
      .setInputFiles({ name: 'resumable.png', mimeType: 'image/png', buffer: fileData });
    let signal: () => void = () => {};
    const blocked = new Promise<void>((r) => (signal = r));
    let release: () => void = () => {};
    const gate = new Promise<void>((r) => (release = r));
    let paused = false;
    const offsets: number[] = [];
    await page.route('**/api/v1/uploads/*', async (route) => {
      if (route.request().method() !== 'PATCH') {
        await route.continue();
        return;
      }
      const offset = Number(route.request().headers()['upload-offset']);
      offsets.push(offset);
      if (offset > 0 && !paused) {
        paused = true;
        signal();
        await gate;
        await route.abort().catch(() => {});
      } else await route.continue();
    });
    await page.getByRole('button', { name: 'Upload images', exact: true }).click();
    await blocked;
    await page.getByRole('button', { name: 'Pause', exact: true }).click();
    release();
    await expect(page.getByRole('button', { name: 'Resume', exact: true })).toBeVisible();
    const pending = await (await page.request.get('/api/v1/uploads')).json();
    expect(pending).toHaveLength(1);
    expect(pending[0].offset).toBe(1024 * 1024);
    await page.reload();
    await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
    await page.keyboard.press('u');
    await expect(
      page.getByRole('heading', { name: 'Continue an interrupted upload' })
    ).toBeVisible();
    const chooser = page.waitForEvent('filechooser');
    await page.getByRole('button', { name: 'Choose original', exact: true }).click();
    await (
      await chooser
    ).setFiles({ name: 'resumable.png', mimeType: 'image/png', buffer: fileData });
    await page.getByRole('button', { name: 'Resume', exact: true }).click();
    await expect(page.getByText('1 of 1 uploaded')).toBeVisible({ timeout: 30000 });
    expect(offsets.filter((v) => v === 0)).toHaveLength(1);
    await page.getByRole('button', { name: 'Done', exact: true }).click();
    await expect(page.getByText('resumable', { exact: true }).first()).toBeVisible();
    expect(errors).toEqual([]);
  } finally {
    await page.request.delete('/api/v1/account', {
      headers: { Origin: origin },
      data: { confirmation: creds.email, password: creds.password }
    });
    await request.patch('/api/v1/admin/users/' + id, {
      headers: { Origin: origin },
      data: { disabled: true }
    });
  }
});
test('a role without library access opens settings without forbidden gallery requests', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const role = 'uploader-' + crypto.randomBytes(4).toString('hex');
  expect(
    (
      await request.post('/api/v1/admin/roles', {
        headers: { Origin: origin },
        data: { name: role, permissions: ['upload'] }
      })
    ).ok()
  ).toBeTruthy();
  const creds = {
    name: 'Upload role',
    email: `role-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role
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
    await expect(page.getByRole('heading', { name: 'Make it personal.' })).toBeVisible();
    await expect(
      page.getByRole('navigation', { name: 'Main navigation' }).getByRole('button')
    ).toHaveCount(0);
    await page.getByRole('button', { name: 'ShareX integration', exact: true }).click();
    await expect(page.getByRole('button', { name: 'New profile', exact: true })).toBeVisible();
  } finally {
    await page.request.delete('/api/v1/account', {
      headers: { Origin: origin },
      data: { confirmation: creds.email, password: creds.password }
    });
    await request.patch('/api/v1/admin/users/' + id, {
      headers: { Origin: origin },
      data: { disabled: true }
    });
    await request.delete('/api/v1/admin/roles/' + role, { headers: { Origin: origin } });
  }
});
