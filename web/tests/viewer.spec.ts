import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test.use({ hasTouch: true });
test('viewer copies real pixels, compares originals, plays slides and handles touch gestures', async ({
  page,
  request,
  context
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Viewer browser',
    email: `viewer-${crypto.randomBytes(6).toString('hex')}@example.test`,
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
    for (const name of ['Viewer one', 'Viewer two'])
      expect(
        (
          await page.request.post('/api/v1/upload', {
            headers: { Origin: origin },
            multipart: {
              file: {
                name: name + '.png',
                mimeType: 'image/png',
                buffer: fs.readFileSync('tests/fixtures/viewer.png')
              }
            }
          })
        ).ok()
      ).toBeTruthy();
    await page.goto('/');
    await page.getByRole('button', { name: 'Open Viewer one', exact: true }).click();
    await expect(page.locator('.image-stage>img')).toHaveJSProperty('naturalWidth', 1200);
    await page.getByRole('button', { name: 'Actual pixels', exact: true }).click();
    await expect
      .poll(() =>
        page
          .locator('.image-stage>img')
          .evaluate((i) => Math.round(i.getBoundingClientRect().width))
      )
      .toBe(1200);
    await page.getByRole('button', { name: 'Fit to screen', exact: true }).click();
    await chooseOption(page.getByRole('combobox', { name: 'Preview background' }), '#ffffff');
    await expect(page.locator('.image-stage')).toHaveCSS('background-color', 'rgb(255, 255, 255)');
    await page.getByRole('button', { name: 'Noir', exact: true }).click();
    await expect(page.locator('.image-stage>img')).toHaveAttribute('src', /filter=noir/);
    await page.getByRole('button', { name: 'Compare original', exact: true }).click();
    await expect(page.locator('.image-stage>img')).not.toHaveAttribute('src', /filter=/);
    await page.getByRole('button', { name: 'Show adjustments', exact: true }).click();
    await expect(page.locator('.image-stage>img')).toHaveAttribute('src', /filter=noir/);
    await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin });
    await page.getByRole('button', { name: 'Copy image pixels' }).click();
    await expect(page.getByText('Image copied as PNG', { exact: true })).toBeVisible();
    expect(
      await page.evaluate(async () => {
        const items = await navigator.clipboard.read();
        const png = await items[0].getType('image/png');
        const image = await createImageBitmap(png);
        const dimensions = [image.width, image.height];
        image.close();
        return dimensions;
      })
    ).toEqual([1200, 800]);
    await page.getByRole('button', { name: 'Compare images', exact: true }).click();
    await page.getByRole('button', { name: 'Compare with Viewer two', exact: true }).click();
    await expect(page.locator('.comparison-panels img')).toHaveCount(2);
    await page.getByRole('button', { name: 'Close dialog' }).click();
    await chooseOption(page.getByRole('combobox', { name: 'Slideshow interval' }), { label: '2s' });
    await page.getByRole('button', { name: 'Start slideshow' }).click();
    await expect(page.locator('.viewer-file')).toContainText('Viewer two', { timeout: 6000 });
    await page.getByRole('button', { name: 'Pause slideshow' }).click();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Fit to screen', exact: true }).click();
    const cdp = await context.newCDPSession(page);
    const stage = await page.locator('.image-stage').boundingBox();
    if (!stage) throw new Error('Missing preview');
    const cx = stage.x + stage.width / 2,
      cy = stage.y + stage.height / 2;
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [
        { x: cx - 40, y: cy, id: 0 },
        { x: cx + 40, y: cy, id: 1 }
      ]
    });
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchMove',
      touchPoints: [
        { x: cx - 90, y: cy, id: 0 },
        { x: cx + 90, y: cy, id: 1 }
      ]
    });
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await expect.poll(() => page.locator('.zoom-label').innerText()).toMatch(/2\d\d%/);
    await page.getByRole('button', { name: 'Fit to screen', exact: true }).click();
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [{ x: cx + 95, y: cy, id: 0 }]
    });
    for (let i = 1; i <= 5; i++)
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [{ x: cx + 95 - i * 38, y: cy, id: 0 }]
      });
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await expect(page.locator('.viewer-file')).toContainText('Viewer one');
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page.screenshot({
      path: '../test-results/viewer-touch-mobile.png',
      fullPage: false,
      animations: 'disabled'
    });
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
