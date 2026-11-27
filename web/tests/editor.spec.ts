import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('editable layers, geometry and comparison export flattened redaction without changing the original', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Editor browser',
    email: `editor-${crypto.randomBytes(6).toString('hex')}@example.test`,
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
    const uploaded = await (
      await page.request.post('/api/v1/upload', {
        headers: { Origin: origin },
        multipart: {
          file: {
            name: 'Layer study.png',
            mimeType: 'image/png',
            buffer: fs.readFileSync('tests/fixtures/viewer.png')
          }
        }
      })
    ).json();
    const original = await (await page.request.get('/i/' + uploaded.id + '.png')).body();
    await page.goto('/');
    await page.getByRole('button', { name: 'Open Layer study', exact: true }).click();
    await page.getByRole('button', { name: 'Edit image', exact: true }).click();
    const canvas = page.getByLabel('Image editing canvas');
    await expect(page.getByRole('button', { name: 'Save a new image', exact: true })).toBeEnabled();
    const centre = () =>
      canvas.evaluate((c: HTMLCanvasElement) =>
        Array.from(c.getContext('2d')!.getImageData(c.width / 2, c.height / 2, 1, 1).data)
      );
    const before = await centre();
    async function drag(x1: number, y1: number, x2: number, y2: number) {
      const r = (await canvas.boundingBox())!;
      await page.mouse.move(r.x + r.width * x1, r.y + r.height * y1);
      await page.mouse.down();
      await page.mouse.move(r.x + r.width * x2, r.y + r.height * y2, { steps: 8 });
      await page.mouse.up();
    }
    await page.getByRole('button', { name: 'Permanent redaction', exact: true }).click();
    await drag(0.2, 0.2, 0.8, 0.8);
    expect(await centre()).toEqual([0, 0, 0, 255]);
    await page.getByRole('checkbox', { name: 'Show Permanent redaction layer 1' }).uncheck();
    expect(await centre()).toEqual(before);
    await page.getByRole('checkbox', { name: 'Show Permanent redaction layer 1' }).check();
    expect(await centre()).toEqual([0, 0, 0, 255]);
    await page.getByRole('button', { name: 'Circle', exact: true }).click();
    await drag(0.1, 0.1, 0.9, 0.9);
    await expect(page.getByRole('checkbox', { name: 'Show Circle layer 2' })).toBeVisible();
    await page.getByRole('button', { name: 'Move layer 2 earlier' }).click();
    await expect(page.getByRole('checkbox', { name: 'Show Circle layer 1' })).toBeVisible();
    await page.getByRole('button', { name: 'Delete layer 1' }).click();
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await expect(page.getByRole('checkbox', { name: 'Show Circle layer 1' })).toBeVisible();
    await page.getByRole('button', { name: 'Redo', exact: true }).click();
    await expect(page.getByRole('checkbox', { name: 'Show Circle layer 1' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Size & colour', exact: true }).click();
    await page.locator('.editor-overlay').getByLabel('Width', { exact: true }).fill('600');
    await expect(page.locator('.editor-overlay').getByLabel('Height', { exact: true })).toHaveValue(
      '400'
    );
    await page.getByRole('button', { name: 'Resize', exact: true }).click();
    await expect(canvas).toHaveJSProperty('width', 600);
    await expect(canvas).toHaveJSProperty('height', 400);
    await page.getByRole('button', { name: 'Size & colour', exact: true }).click();
    await page.getByRole('button', { name: 'Crop', exact: true }).click();
    await chooseOption(page.getByRole('combobox', { name: 'Crop aspect ratio' }), { label: '1:1' });
    await drag(0.2, 0.2, 0.8, 0.8);
    await page.getByRole('button', { name: /Apply crop/ }).click();
    expect(await canvas.evaluate((c: HTMLCanvasElement) => [c.width, c.height])).toEqual([
      320, 320
    ]);
    expect(await centre()).toEqual([0, 0, 0, 255]);
    await page.getByRole('button', { name: 'Before & after', exact: true }).click();
    await expect(canvas).toHaveJSProperty('width', 1200);
    await page.getByRole('button', { name: 'Show edits', exact: true }).click();
    await expect(canvas).toHaveJSProperty('width', 320);
    await page.screenshot({
      path: '../test-results/editor-layers-desktop.png',
      fullPage: false,
      animations: 'disabled'
    });
    const complete = page.waitForResponse(
      (r) => /\/api\/v1\/uploads\/[^/]+\/complete$/.test(r.url()) && r.request().method() === 'POST'
    );
    await page.getByRole('button', { name: 'Save a new image', exact: true }).click();
    const edited = await (await complete).json();
    expect(edited.id).not.toBe(uploaded.id);
    const output = await page.evaluate(async (id: string) => {
      const im = new Image();
      im.src = '/i/' + id + '.png';
      await im.decode();
      const c = document.createElement('canvas');
      c.width = im.width;
      c.height = im.height;
      const ctx = c.getContext('2d')!;
      ctx.drawImage(im, 0, 0);
      return {
        width: im.width,
        height: im.height,
        pixel: Array.from(ctx.getImageData(100, 100, 1, 1).data)
      };
    }, edited.id);
    expect(output).toEqual({ width: 320, height: 320, pixel: [0, 0, 0, 255] });
    expect(await (await page.request.get('/i/' + uploaded.id + '.png')).body()).toEqual(original);
    await page.getByRole('button', { name: 'Edit image', exact: true }).click();
    await expect(page.getByRole('dialog', { name: 'Image editor' })).toBeFocused();
    await page.keyboard.press('Shift+Tab');
    expect(
      await page.evaluate(() => !!document.activeElement?.closest('.editor-overlay'))
    ).toBeTruthy();
    await page.setViewportSize({ width: 390, height: 844 });
    await chooseOption(page.getByRole('combobox', { name: 'Save destination' }), 'version');
    await page.getByRole('textbox', { name: 'Version label' }).fill('Redacted review');
    await page.getByRole('button', { name: 'Permanent redaction', exact: true }).click();
    await drag(0.2, 0.2, 0.8, 0.8);
    expect(await centre()).toEqual([0, 0, 0, 255]);
    expect(
      await page.locator('.editor-overlay').evaluate((e) => e.scrollWidth <= e.clientWidth)
    ).toBeTruthy();
    await page.screenshot({ path: '../test-results/editor-mobile.png', animations: 'disabled' });
    const versionResponse = page.waitForResponse(
      (r) => /\/api\/v1\/images\/[^/]+\/versions$/.test(r.url()) && r.request().method() === 'POST'
    );
    await page.getByRole('button', { name: 'Save version', exact: true }).click();
    const version = await (await versionResponse).json();
    expect(version.success).toBeTruthy();
    await expect(page.getByRole('dialog', { name: 'Version history' })).toBeVisible();
    await page.getByRole('button', { name: /Redacted review/ }).click();
    const versionImg = page.locator('.version-preview img');
    await expect(versionImg).toHaveAttribute('src', new RegExp(version.id));
    await expect
      .poll(() => versionImg.evaluate((im: HTMLImageElement) => im.complete && im.naturalWidth))
      .toBe(1200);
    await page.getByRole('button', { name: 'Delete version', exact: true }).click();
    await page.getByRole('button', { name: 'Permanently delete version', exact: true }).click();
    await expect(page.getByRole('button', { name: /Redacted review/ })).toHaveCount(0);
    expect((await page.request.get(`/i/${uploaded.id}.png?version=${version.id}`)).status()).toBe(
      404
    );
    expect(await (await page.request.get('/i/' + uploaded.id + '.png')).body()).toEqual(original);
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
