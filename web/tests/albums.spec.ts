import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('a folder album publishes a custom cover, password gate, slideshow and revocable downloads', async ({
  page,
  request,
  browser
}) => {
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Album browser',
    email: `album-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  expect(
    (await request.post('/api/v1/admin/users', { headers: { Origin: origin }, data: creds })).ok()
  ).toBeTruthy();
  const visitor = await browser.newContext({
    baseURL: origin,
    viewport: { width: 1440, height: 1000 }
  });
  const albumPage = await visitor.newPage();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  albumPage.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: creds });
    const folder = await (
      await page.request.post('/api/v1/folders', {
        headers: { Origin: origin },
        data: { name: 'Travel notes' }
      })
    ).json();
    const photos: { id: string }[] = [];
    for (const name of ['Highland one', 'Highland two'])
      photos.push(
        await (
          await page.request.post('/api/v1/upload?folder=' + folder.id, {
            headers: { Origin: origin },
            multipart: {
              file: {
                name: name + '.png',
                mimeType: 'image/png',
                buffer: fs.readFileSync('tests/fixtures/viewer.png')
              }
            }
          })
        ).json()
      );
    await page.goto('/');
    await page
      .getByRole('navigation', { name: 'Main navigation' })
      .getByRole('button', { name: 'Folders', exact: true })
      .click();
    await page.getByRole('button', { name: 'Share Travel notes as album', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Share an album' });
    await dialog.getByLabel('Album title').fill('Field notes');
    await dialog.getByLabel('Description', { exact: true }).fill('A few moments from the road.');
    await dialog.getByLabel('Album password').fill('a private travel album');
    await chooseOption(dialog.getByRole('combobox', { name: 'Album cover' }), photos[0].id);
    await dialog.getByRole('button', { name: 'Publish album' }).click();
    const result = page.getByRole('dialog', { name: 'An album to remember' });
    await expect(result).toBeVisible();
    const url = await result.getByLabel('Album link', { exact: true }).inputValue();
    const alias = new URL(url).pathname.split('/').pop()!;
    await albumPage.goto(url);
    await expect(albumPage.getByRole('heading', { name: 'A private collection.' })).toBeVisible();
    await expect(albumPage.locator('.album-card')).toHaveCount(0);
    await albumPage.getByLabel('Album password').fill('a private travel album');
    await albumPage.getByRole('button', { name: 'Open album', exact: true }).click();
    await expect(
      albumPage.getByRole('heading', { name: 'Field notes', exact: true })
    ).toBeVisible();
    await expect(albumPage.locator('.album-card')).toHaveCount(2);
    await expect(albumPage.locator('.album-cover')).toHaveAttribute(
      'src',
      new RegExp(photos[0].id)
    );
    await albumPage.screenshot({
      path: '../test-results/album-desktop.png',
      animations: 'disabled'
    });
    await albumPage.getByRole('button', { name: 'Open Highland one', exact: true }).click();
    await expect
      .poll(() =>
        albumPage
          .locator('.album-lightbox img')
          .evaluate((im: HTMLImageElement) => im.complete && im.naturalWidth)
      )
      .toBe(1200);
    await albumPage.getByRole('button', { name: 'Next image', exact: true }).click();
    await expect(albumPage.getByRole('dialog', { name: 'Highland two' })).toBeVisible();
    await albumPage.getByRole('button', { name: 'Start album slideshow' }).click();
    await expect(albumPage.getByRole('dialog', { name: 'Highland one' })).toBeVisible({
      timeout: 6500
    });
    await albumPage.getByRole('button', { name: 'Pause album slideshow' }).click();
    const pending = albumPage.waitForEvent('download');
    await albumPage.getByRole('link', { name: 'Download', exact: true }).click();
    const download = await pending;
    expect(
      fs
        .readFileSync((await download.path())!)
        .subarray(0, 8)
        .toString('hex')
    ).toBe('89504e470d0a1a0a');
    await albumPage.getByRole('button', { name: 'Close dialog' }).click();
    await albumPage.setViewportSize({ width: 390, height: 844 });
    expect(
      await albumPage.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await albumPage.screenshot({
      path: '../test-results/album-mobile.png',
      animations: 'disabled'
    });
    await result.getByRole('button', { name: 'Done', exact: true }).click();
    await page.getByRole('button', { name: 'Shared links', exact: true }).click();
    await expect(page.getByText('Field notes', { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Revoke album', exact: true }).click();
    await expect(page.getByText('Revoked', { exact: true })).toBeVisible();
    expect((await albumPage.request.get(`/i/${photos[0].id}.png?album=${alias}`)).status()).toBe(
      404
    );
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
