import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('transform controls deliver cropped effects, measured bytes and real quality previews', async ({
  page,
  request
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Processing browser',
    email: `processing-${crypto.randomBytes(6).toString('hex')}@example.test`,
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
    const response = await page.request.post('/api/v1/upload', {
      headers: { Origin: origin },
      multipart: {
        file: {
          name: 'Processing study.png',
          mimeType: 'image/png',
          buffer: fs.readFileSync('tests/fixtures/viewer.png')
        }
      }
    });
    expect(response.ok()).toBeTruthy();
    const uploaded = await response.json();
    const original = await (await page.request.get(`/i/${uploaded.id}.png`)).body();
    await page.goto('/');
    await page.getByRole('button', { name: 'Open Processing study', exact: true }).click();
    await page.getByLabel('Width', { exact: true }).fill('600');
    await page.getByLabel('Width', { exact: true }).press('Tab');
    await page.getByText('Crop, effects & watermark', { exact: true }).click();
    await page.getByRole('checkbox', { name: 'Crop source image' }).check();
    await page.getByLabel('Crop width', { exact: true }).fill('600');
    await page.getByLabel('Crop height', { exact: true }).fill('400');
    await page.getByRole('slider', { name: /^Exposure/ }).evaluate((el: HTMLInputElement) => {
      el.value = '1';
      el.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await page.getByLabel('Watermark text').fill('LUMA');
    const preview = page.locator('.image-stage>img');
    await expect(preview).toHaveAttribute('src', /exposure=1/);
    await expect(preview).toHaveAttribute('src', /crop=0%2C0%2C600%2C400/);
    await expect
      .poll(() => preview.evaluate((el: HTMLImageElement) => el.complete && el.naturalWidth))
      .toBe(600);
    await page.getByText('File size & quality comparison', { exact: true }).click();
    await page.getByRole('button', { name: 'Measure output', exact: true }).click();
    await expect(page.locator('.output-size')).toContainText('of the original file size');
    await page.getByRole('button', { name: 'Compare JPG quality', exact: true }).click();
    await expect(page.locator('.quality-comparisons img')).toHaveCount(2);
    await expect
      .poll(() =>
        page
          .locator('.quality-comparisons img')
          .evaluateAll((els) =>
            els.every(
              (el) =>
                (el as HTMLImageElement).complete && (el as HTMLImageElement).naturalWidth === 600
            )
          )
      )
      .toBeTruthy();
    await page.getByRole('button', { name: 'GIF', exact: true }).click();
    await page.getByRole('checkbox', { name: 'Dither GIF colours' }).check();
    await expect(preview).toHaveAttribute('src', /dither=true/);
    await expect
      .poll(() => preview.evaluate((el: HTMLImageElement) => el.complete && el.naturalWidth))
      .toBe(600);
    expect(await (await page.request.get(`/i/${uploaded.id}.png`)).body()).toEqual(original);
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page.screenshot({
      path: '../test-results/processing-mobile.png',
      animations: 'disabled'
    });
    expect(errors).toEqual([]);
  } finally {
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
