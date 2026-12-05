import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
const account = JSON.parse(fs.readFileSync(path.resolve('../.data/test-account.json'), 'utf8'));
const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAHgAAABQCAIAAABd+SbeAAAAzElEQVR4nO3QQRHAIADAMMDjHKATbVOx8liioNf57DP43rod8BdGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOjIC/rhAhfxj1+6AAAAAElFTkSuQmCC',
  'base64'
);
test.beforeEach(async ({ page }) => {
  await page.goto('/');
  await page.getByLabel('Email address').fill(account.email);
  await page.getByLabel('Password', { exact: true }).fill(account.password);
  await page.getByRole('button', { name: 'Sign in to your space' }).click();
  await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
});
test('real upload, favorite, viewer transforms, metadata, trash and restore', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.getByRole('button', { name: 'Upload images', exact: false }).first().click();
  await page
    .getByLabel('Choose images, videos, audio, PDFs or ZIP archives')
    .setInputFiles({ name: 'browser-workflow.png', mimeType: 'image/png', buffer: png });
  await page
    .getByRole('dialog')
    .getByRole('button', { name: 'Upload images', exact: true })
    .click();
  await expect(page.getByText('1 of 1 uploaded')).toBeVisible({ timeout: 30000 });
  await page.getByRole('button', { name: 'Done', exact: true }).click();
  await page.getByRole('button', { name: 'Open browser-workflow', exact: true }).first().click();
  await expect(page.getByRole('heading', { name: 'Make it your own' })).toBeVisible();
  await page.getByRole('button', { name: 'Add favorite', exact: true }).click();
  await page.getByRole('button', { name: 'Noir', exact: true }).click();
  await expect(page.locator('.image-stage>img')).toHaveAttribute('src', /filter=noir/);
  await expect(page.locator('.image-stage>img')).toHaveJSProperty('naturalWidth', 120);
  await page.getByRole('button', { name: 'Details', exact: true }).click();
  await page.getByLabel('Description', { exact: true }).fill('Updated through the actual browser.');
  await page.getByRole('button', { name: 'Save details', exact: true }).click();
  await expect(page.getByText('Image details saved').last()).toBeVisible();
  await page.getByRole('button', { name: 'Move image to trash', exact: true }).click();
  await page
    .getByRole('dialog')
    .getByRole('button', { name: 'Move to trash', exact: true })
    .click();
  await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
  await page
    .getByRole('navigation', { name: 'Tools' })
    .getByRole('button', { name: /Trash/ })
    .click();
  await page.getByRole('button', { name: 'Restore browser-workflow', exact: true }).first().click();
  await expect(page.getByText('Image restored', { exact: true })).toBeVisible();
  expect(errors).toEqual([]);
});
test('folder creation, search, command palette and persisted theme', async ({ page }) => {
  const name = 'Browser folder ' + Date.now();
  await page.getByRole('button', { name: 'New folder', exact: true }).click();
  await page.getByRole('dialog').getByLabel('Name', { exact: true }).fill(name);
  await page
    .getByRole('dialog')
    .getByRole('button', { name: 'Create folder', exact: true })
    .click();
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('button', { name: 'Folders', exact: true })
    .click();
  await expect(page.getByRole('heading', { name, exact: true })).toBeVisible();
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('dialog', { name: 'Find your focus' })).toBeVisible();
  await page.getByRole('dialog').getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Ocean', exact: true }).click();
  await page.getByRole('button', { name: 'Save preferences' }).click();
  await expect(page.getByText('Your preferences are saved')).toBeVisible();
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ocean');
});
test('ShareX builder exports valid config and server routing changes', async ({ page }) => {
  await page.getByRole('button', { name: /ShareX integration/ }).click();
  await page.getByRole('button', { name: 'New profile', exact: true }).click();
  await page.getByLabel('Profile name').fill('Browser ShareX ' + Date.now());
  await chooseOption(page.getByLabel('Date folders'), 'month');
  await page.getByRole('button', { name: 'Create & export' }).click();
  await expect(page.getByRole('heading', { name: 'Your workflow is ready.' })).toBeVisible();
  const downloadPromise = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download ShareX configuration' }).click();
  const download = await downloadPromise;
  const cfg = JSON.parse(fs.readFileSync((await download.path())!, 'utf8'));
  expect(cfg.RequestMethod).toBe('POST');
  expect(cfg.Body).toBe('MultipartFormData');
  expect(cfg.URL).toBe('{json:url}');
  expect(cfg.Headers.Authorization).toMatch(/^Bearer [a-f0-9]{64}$/);
  await page
    .locator('input[type=file]')
    .setInputFiles({ name: 'profile-browser.png', mimeType: 'image/png', buffer: png });
  await expect(page.getByText(/Test upload succeeded/)).toBeVisible({ timeout: 30000 });
});
test('mobile layout stays usable without overflow', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.getByRole('heading', { name: 'Your creative space.' })).toBeVisible();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)
  ).toBeTruthy();
  await page.getByRole('button', { name: 'Open navigation' }).click();
  await page
    .getByRole('navigation', { name: 'Tools' })
    .getByRole('button', { name: 'Analytics', exact: true })
    .click();
  await expect(page.getByRole('heading', { name: 'Your space, by the numbers.' })).toBeVisible();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)
  ).toBeTruthy();
  await page.screenshot({ path: '../test-results/mobile-analytics.png', fullPage: true });
});

test('canvas redaction exports opaque pixels while preserving the original', async ({ page }) => {
  const title = 'redaction-' + Date.now();
  const response = await page.request.post('/api/v1/upload?visibility=private', {
    headers: { Origin: new URL(page.url()).origin },
    multipart: { file: { name: title + '.png', mimeType: 'image/png', buffer: png } }
  });
  expect(response.ok()).toBeTruthy();
  const original = await response.json();
  const originalBytes = await (await page.request.get('/i/' + original.id + '.png')).body();
  await page.reload();
  await page.getByRole('button', { name: 'Open ' + title, exact: true }).click();
  await page.getByRole('button', { name: 'Edit image', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Save a new image' })).toBeEnabled();
  await page.getByRole('button', { name: 'Permanent redaction', exact: true }).click();
  const canvas = page.getByLabel('Image editing canvas');
  const box = (await canvas.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.8, box.y + box.height * 0.8, { steps: 8 });
  await page.mouse.up();
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  const saved = page.waitForResponse(
    (r) => /\/api\/v1\/uploads\/[^/]+\/complete$/.test(r.url()) && r.request().method() === 'POST'
  );
  await page.getByRole('button', { name: 'Save a new image' }).click();
  const edited = await (await saved).json();
  expect(edited.id).not.toBe(original.id);
  const pixel = await page.evaluate(async (id: string) => {
    const image = new Image();
    image.src = '/i/' + id + '.png';
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = image.width;
    canvas.height = image.height;
    const ctx = canvas.getContext('2d')!;
    ctx.drawImage(image, 0, 0);
    return Array.from(ctx.getImageData(60, 40, 1, 1).data);
  }, edited.id);
  expect(pixel).toEqual([0, 0, 0, 255]);
  expect(await (await page.request.get('/i/' + original.id + '.png')).body()).toEqual(
    originalBytes
  );
});

test('shared viewer renders metadata server-side and hides private images', async ({
  page,
  browser
}) => {
  const origin = new URL(page.url()).origin;
  const response = await page.request.post('/api/v1/upload?visibility=unlisted', {
    headers: { Origin: origin },
    multipart: { file: { name: 'public-viewer-check.png', mimeType: 'image/png', buffer: png } }
  });
  expect(response.ok()).toBeTruthy();
  const image = await response.json();
  const anonymous = await browser.newContext();
  const shared = await anonymous.newPage();
  const rendered = await shared.goto(origin + '/view/' + image.id);
  expect(rendered!.status()).toBe(200);
  expect(await rendered!.text()).toContain('property="og:image"');
  await expect(shared.locator('.public-image img')).toHaveJSProperty('naturalWidth', 120);
  const changed = await page.request.patch('/api/v1/images/' + image.id, {
    headers: { Origin: origin },
    data: { visibility: 'private' }
  });
  expect(changed.ok()).toBeTruthy();
  expect((await shared.reload())!.status()).toBe(404);
  await expect(shared.locator('.public-image img')).toHaveCount(0);
  await anonymous.close();
});
