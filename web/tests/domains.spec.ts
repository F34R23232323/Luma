import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('DNS verification exposes a real ShareX destination and removing it revokes the hostname', async ({
  page,
  request
}) => {
  const hostname = `browser-${crypto.randomBytes(6).toString('hex')}.delivery.example.test`;
  const profileName = `Domain browser ${Date.now()}`;
  let id = '';
  let profileId = '';
  let imageId = '';
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  try {
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'Administration', exact: true }).click();
    await page.getByRole('button', { name: 'Add domain', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Add a delivery domain' });
    await dialog.getByLabel('Hostname').fill(hostname);
    await chooseOption(dialog.getByLabel('Image URL pattern'), '/media/');
    await dialog.getByRole('button', { name: 'Add domain', exact: true }).click();
    await expect(dialog).not.toBeVisible();
    const card = page.locator('.domain-card').filter({ hasText: hostname });
    await expect(card.getByText('DNS verification needed')).toBeVisible();
    const data = await (await page.request.get('/api/v1/admin/domains')).json();
    const domain = data.domains.find((d: { hostname: string }) => d.hostname === hostname);
    id = domain.id;
    expect(
      (
        await request.post('http://localhost:18054/records', {
          data: { name: `_luma.${hostname}`, values: [domain.challenge] }
        })
      ).ok()
    ).toBeTruthy();
    await card.getByRole('button', { name: 'Verify DNS', exact: true }).click();
    await expect(card.getByText('Verified · check HTTPS')).toBeVisible();
    await expect(page.locator('.toast')).toHaveCount(0, { timeout: 6000 });
    await page.screenshot({ path: '../test-results/domains-desktop.png', animations: 'disabled' });
    await page.getByRole('button', { name: /ShareX integration/ }).click();
    await page.getByRole('button', { name: 'New profile', exact: true }).click();
    await page.getByLabel('Profile name').fill(profileName);
    await page.getByText('Processing & links', { exact: true }).click();
    await chooseOption(page.getByLabel('Delivery domain'), id);
    await page.getByRole('button', { name: 'Create & export', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Your workflow is ready.' })).toBeVisible();
    const pending = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Download ShareX configuration' }).click();
    const config = JSON.parse(fs.readFileSync((await (await pending).path())!, 'utf8'));
    const profiles = await (await page.request.get('/api/v1/profiles')).json();
    profileId = profiles.find((p: { name: string }) => p.name === profileName).id;
    const result = await page.request.post(config.RequestURL, {
      headers: config.Headers,
      multipart: {
        file: {
          name: 'domain-browser.png',
          mimeType: 'image/png',
          buffer: fs.readFileSync('tests/fixtures/viewer.png')
        }
      }
    });
    expect(result.ok()).toBeTruthy();
    const upload = await result.json();
    imageId = upload.id;
    expect(upload.url).toBe(`https://${hostname}/media/${imageId}.png`);
    const delivered = await request.get(`/media/${imageId}.png`, { headers: { Host: hostname } });
    expect(delivered.ok()).toBeTruthy();
    expect((await delivered.body()).subarray(0, 8).toString('hex')).toBe('89504e470d0a1a0a');
    await page.getByRole('button', { name: 'Close dialog', exact: true }).click();
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'Administration', exact: true }).click();
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page
      .locator('.domains-panel')
      .screenshot({ path: '../test-results/domains-mobile.png', animations: 'disabled' });
    await page.getByRole('button', { name: `Remove domain ${hostname}` }).click();
    await page
      .getByRole('dialog', { name: 'Remove this domain?' })
      .getByRole('button', { name: 'Remove domain', exact: true })
      .click();
    await expect(page.locator('.domain-card').filter({ hasText: hostname })).toHaveCount(0);
    expect(
      (await request.get(`/media/${imageId}.png`, { headers: { Host: hostname } })).status()
    ).toBe(421);
    expect(errors).toEqual([]);
  } finally {
    test.setTimeout(test.info().timeout + 10000);
    if (id)
      await page.request.delete('/api/v1/admin/domains/' + id, { headers: { Origin: origin } });
    if (profileId)
      await page.request.delete('/api/v1/profiles/' + profileId, { headers: { Origin: origin } });
    if (imageId)
      await page.request.delete('/api/v1/images/' + imageId, { headers: { Origin: origin } });
  }
});
