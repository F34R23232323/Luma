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
test('folder settings, automatic collection rules and ZIP downloads use persisted data', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Spaces browser',
    email: `spaces-${crypto.randomBytes(6).toString('hex')}@example.test`,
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
    const folder = await (
      await page.request.post('/api/v1/folders', {
        headers: { Origin: origin },
        data: { name: 'Studio' }
      })
    ).json();
    const uploaded = await (
      await page.request.post(`/api/v1/upload?folder=${folder.id}`, {
        headers: { Origin: origin },
        multipart: { file: { name: 'Study.png', mimeType: 'image/png', buffer: png } }
      })
    ).json();
    await page.request.patch('/api/v1/images/' + uploaded.id, {
      headers: { Origin: origin },
      data: { rating: 5, tags: ['work/design'] }
    });
    await page.goto('/');
    await page
      .getByRole('navigation', { name: 'Main navigation' })
      .getByRole('button', { name: 'Folders', exact: true })
      .click();
    await page.getByRole('button', { name: 'Settings for Studio', exact: true }).click();
    await page.getByLabel('Description', { exact: true }).fill('A home for finished work.');
    await chooseOption(page.getByRole('combobox', { name: 'Folder icon', exact: true }), 'camera');
    await page.getByLabel('Pin folder', { exact: true }).check();
    await page.getByRole('button', { name: 'Use Study as cover', exact: true }).click();
    await page.getByLabel('Set upload defaults for this folder').check();
    await page.getByLabel('Automatic tags', { exact: true }).fill('work/design');
    await chooseOption(page.getByRole('combobox', { name: 'Output format', exact: true }), 'webp');
    await page.getByRole('button', { name: 'Save folder', exact: true }).click();
    await expect(page.getByText('Folder saved', { exact: true })).toBeVisible();
    const actual = (await (await page.request.get('/api/v1/folders')).json()).find(
      (f: { id: string }) => f.id === folder.id
    );
    expect(actual.icon).toBe('camera');
    expect(actual.pinned).toBe(true);
    expect(actual.cover_image).toBe(uploaded.id);
    expect(actual.defaults.format).toBe('webp');
    const pending = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Download Studio as ZIP', exact: true }).click();
    const zip = fs.readFileSync((await (await pending).path())!);
    expect(zip.subarray(0, 4).toString('hex')).toBe('504b0304');
    await page
      .getByRole('navigation', { name: 'Main navigation' })
      .getByRole('button', { name: 'Collections', exact: true })
      .click();
    await page.getByRole('button', { name: 'New collection', exact: true }).click();
    await page.getByLabel('Name', { exact: true }).fill('Finished work');
    await chooseOption(page
      .getByRole('combobox', { name: 'Collection type', exact: true }), { label: 'Smart collection' });
    await page.getByLabel('Tag', { exact: true }).fill('work/design');
    await chooseOption(page
      .getByRole('combobox', { name: 'Minimum rating', exact: true }), { label: '4 stars' });
    await page.getByLabel('Within the last days').fill('30');
    await page.getByRole('button', { name: 'Save collection', exact: true }).click();
    await expect(page.getByText('Collection saved', { exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: /Finished work.*1 image.*Smart collection/ })).toBeVisible();
    await page.screenshot({
      path: '../test-results/smart-collections-desktop.png',
      fullPage: true,
      animations: 'disabled'
    });
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page.screenshot({
      path: '../test-results/smart-collections-mobile.png',
      fullPage: true,
      animations: 'disabled'
    });
    await page.getByRole('button', { name: /Finished work Automatically collected/ }).click();
    await expect(page.getByRole('button', { name: 'Open Study', exact: true })).toBeVisible();
    expect(errors).toEqual([]);
  } finally {
    test.setTimeout(test.info().timeout + 10000);
    expect(
      (
        await page.request.delete('/api/v1/account', {
          headers: { Origin: origin },
          data: { confirmation: creds.email, password: creds.password }
        })
      ).ok()
    ).toBeTruthy();
  }
});
