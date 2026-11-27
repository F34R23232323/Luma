import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('protected sharing creates a working password gate and immediately revokes cached access', async ({
  page,
  request,
  browser
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Sharing browser',
    email: `share-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  expect(
    (await request.post('/api/v1/admin/users', { headers: { Origin: origin }, data: creds })).ok()
  ).toBeTruthy();
  const visitor = await browser.newContext({
    baseURL: origin,
    viewport: { width: 390, height: 844 }
  });
  const shared = await visitor.newPage();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  shared.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: creds });
    const uploaded = await (
      await page.request.post('/api/v1/upload', {
        headers: { Origin: origin },
        multipart: {
          file: {
            name: 'Private review.png',
            mimeType: 'image/png',
            buffer: fs.readFileSync('tests/fixtures/viewer.png')
          }
        }
      })
    ).json();
    await page.request.patch(`/api/v1/images/${uploaded.id}`, {
      headers: { Origin: origin },
      data: { description: 'Approved review description' }
    });
    await page.goto('/');
    await page.getByRole('button', { name: 'Open Private review', exact: true }).click();
    await page.getByRole('button', { name: 'Share', exact: true }).click();
    await page.getByRole('button', { name: 'Create a protected link', exact: true }).click();
    const modal = page.getByRole('dialog', { name: 'Share with care' });
    await modal.getByLabel('Link label').fill('Protected client review');
    await modal.getByLabel('Link password').fill('a secure review password');
    await modal.getByRole('checkbox', { name: 'Allow original downloads' }).uncheck();
    await modal.getByRole('checkbox', { name: 'Allow transformations' }).uncheck();
    await modal.getByRole('checkbox', { name: 'Show description', exact: true }).check();
    await modal.getByRole('button', { name: 'Create share link', exact: true }).click();
    const created = page.getByRole('dialog', { name: 'Ready to share' });
    await expect(created).toBeVisible();
    await expect
      .poll(() =>
        created
          .getByAltText('Share link QR code')
          .evaluate((im: HTMLImageElement) => im.complete && im.naturalWidth > 0)
      )
      .toBeTruthy();
    const viewerUrl = await created.getByRole('textbox', { name: /^Image viewer/ }).inputValue();
    const directUrl = await created.getByRole('textbox', { name: /^Direct image/ }).inputValue();
    await shared.goto(viewerUrl);
    await expect(shared.getByRole('heading', { name: 'A little privacy.' })).toBeVisible();
    await expect(shared.locator('.public-image img')).toHaveCount(0);
    await expect(shared.locator('meta[property="og:image"]')).toHaveCount(0);
    await shared.getByLabel('Share password').fill('wrong password');
    await shared.getByRole('button', { name: 'Unlock image' }).click();
    await expect(shared.getByRole('alert')).toHaveText('Incorrect share password.');
    await shared.getByLabel('Share password').fill('a secure review password');
    await shared.getByRole('button', { name: 'Unlock image' }).click();
    await expect(shared.getByRole('heading', { name: 'Private review' })).toBeVisible();
    await expect(shared.getByText('Approved review description')).toBeVisible();
    await expect(shared.getByRole('link', { name: 'Download image' })).toHaveCount(0);
    await expect
      .poll(() =>
        shared
          .locator('.public-image img')
          .evaluate((im: HTMLImageElement) => im.complete && im.naturalWidth)
      )
      .toBe(1200);
    await shared.screenshot({
      path: '../test-results/protected-share-mobile.png',
      animations: 'disabled'
    });
    expect(
      await shared.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await created.getByRole('button', { name: 'Done', exact: true }).click();
    await page.getByRole('button', { name: 'Back to library', exact: true }).click();
    await page.getByRole('button', { name: 'Shared links', exact: true }).click();
    await expect(page.getByText('Protected client review', { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Revoke link', exact: true }).click();
    await expect(page.getByText('Revoked', { exact: true })).toBeVisible();
    expect((await shared.request.get(directUrl)).status()).toBe(404);
    expect(errors).toEqual([]);
  } finally {
    test.setTimeout(test.info().timeout + 10000);
    await visitor.close();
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
