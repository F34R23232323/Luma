import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAHgAAABQCAIAAABd+SbeAAAAzElEQVR4nO3QQRHAIADAMMDjHKATbVOx8liioNf57DP43rod8BdGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOjIC/rhAhfxj1+6AAAAAElFTkSuQmCC',
  'base64'
);
test('bulk copies resume after a failed chunk, rename stable URLs and permanently clear metadata', async ({
  page,
  request
}) => {
  test.setTimeout(90000);
  page.setDefaultTimeout(12000);
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Bulk browser',
    email: `bulk-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  expect(
    (await request.post('/api/v1/admin/users', { headers: { Origin: origin }, data: creds })).ok()
  ).toBeTruthy();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: creds });
    const originals: string[] = [];
    for (const name of ['bulk-one', 'bulk-two']) {
      const upload = await page.request.post('/api/v1/upload?visibility=private', {
        headers: { Origin: origin },
        multipart: { file: { name: name + '.png', mimeType: 'image/png', buffer: png } }
      });
      expect(upload.ok()).toBeTruthy();
      originals.push((await upload.json()).id);
    }
    const originalBytes = await Promise.all(
      originals.map(async (id) => (await page.request.get(`/i/${id}.png`)).body())
    );
    await page.goto('/');
    await page.getByRole('button', { name: 'Select bulk-one', exact: true }).click();
    await page.getByRole('button', { name: 'Select bulk-two', exact: true }).click();
    const open = async () => {
      await page.getByRole('button', { name: 'Bulk tools', exact: true }).click();
      return page.getByRole('dialog', { name: 'Bulk image tools' });
    };
    let dialog = await open();
    await chooseOption(dialog.getByRole('combobox', { name: /Output format/ }), 'webp');
    let interrupted = false;
    await page.route('**/api/v1/uploads/*', async (route) => {
      if (!interrupted && route.request().method() === 'PATCH') {
        interrupted = true;
        await route.fulfill({
          status: 503,
          contentType: 'application/json',
          body: JSON.stringify({ error: 'Simulated interrupted chunk' })
        });
      } else await route.continue();
    });
    await dialog.getByRole('button', { name: 'Create copies' }).click();
    await expect(dialog.getByText('1 / 2 completed', { exact: true })).toBeVisible();
    await expect(dialog.getByText('Simulated interrupted chunk')).toBeVisible();
    await dialog.getByRole('button', { name: 'Continue / retry remaining' }).click();
    await expect(dialog.getByText('2 / 2 completed', { exact: true })).toBeVisible();
    await page.unroute('**/api/v1/uploads/*');
    await dialog.getByRole('button', { name: 'Close', exact: true }).click();
    let listed = (await (await page.request.get('/api/v1/images')).json()).images;
    expect(listed.length).toBe(4);
    expect(listed.filter((i: { extension: string }) => i.extension === 'webp').length).toBe(2);
    for (const item of listed) expect(item.visibility).toBe('private');
    dialog = await open();
    await dialog.getByRole('button', { name: 'Compress', exact: true }).click();
    await dialog.getByRole('button', { name: 'Create copies' }).click();
    await expect(dialog.getByText('2 / 2 completed', { exact: true })).toBeVisible();
    await dialog.getByRole('button', { name: 'Close', exact: true }).click();
    listed = (await (await page.request.get('/api/v1/images')).json()).images;
    expect(listed.length).toBe(6);
    for (const item of listed.filter((i: { extension: string }) => i.extension === 'jpg')) {
      const response = await page.request.get(`/i/${item.id}.jpg`);
      expect(response.headers()['content-type']).toBe('image/jpeg');
      expect((await response.body()).subarray(0, 2).toString('hex')).toBe('ffd8');
    }
    dialog = await open();
    await dialog.getByRole('button', { name: 'Rename', exact: true }).click();
    await dialog.getByLabel('Filename pattern').fill('studio-{n}');
    await dialog.getByRole('button', { name: 'Rename images' }).click();
    await expect(dialog.getByText('2 / 2 completed', { exact: true })).toBeVisible();
    await dialog.getByRole('button', { name: 'Close', exact: true }).click();
    for (let i = 0; i < originals.length; i++) {
      const detail = await (await page.request.get('/api/v1/images/' + originals[i])).json();
      expect(detail.filename).toMatch(/^studio-00[12]\.png$/);
      expect(await (await page.request.get(`/i/${originals[i]}.png`)).body()).toEqual(
        originalBytes[i]
      );
    }
    dialog = await open();
    await dialog.getByRole('button', { name: 'Remove metadata', exact: true }).click();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.screenshot({ path: '../test-results/bulk-mobile.png', fullPage: true });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await dialog.getByRole('checkbox', { name: /I understand/ }).check();
    await dialog.getByRole('button', { name: 'Remove metadata', exact: true }).last().click();
    await expect(dialog.getByText('2 / 2 completed', { exact: true })).toBeVisible();
    for (const id of originals) {
      const detail = await (await page.request.get('/api/v1/images/' + id)).json();
      expect(detail.metadata).toEqual({});
      expect(detail.metadata_removed).toBeTruthy();
    }
    expect(errors).toEqual([]);
  } finally {
    await page.request.delete('/api/v1/account', {
      headers: { Origin: origin },
      data: { confirmation: creds.email, password: creds.password }
    });
  }
});
