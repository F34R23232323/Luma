import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('reports, moderation, cache controls, audit records and operational health work in the browser', async ({
  page,
  request
}) => {
  test.setTimeout(65000);
  await page.request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Operations browser',
    email: `ops-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  const created = await page.request.post('/api/v1/admin/users', {
    headers: { Origin: origin },
    data: creds
  });
  expect(created.ok()).toBeTruthy();
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: creds });
  const title = 'Review fixture ' + Date.now();
  const result = await request.post('/api/v1/upload?visibility=unlisted', {
    headers: { Origin: origin },
    multipart: {
      file: {
        name: title + '.png',
        mimeType: 'image/png',
        buffer: fs.readFileSync('tests/fixtures/viewer.png')
      }
    }
  });
  expect(result.ok()).toBeTruthy();
  const image = await result.json();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.goto('/view/' + image.id);
    await page.getByRole('button', { name: 'Report image', exact: true }).click();
    let dialog = page.getByRole('dialog', { name: 'Report this image' });
    await dialog
      .getByLabel('What should we review?')
      .fill('Please review the browser moderation fixture.');
    await dialog.getByRole('button', { name: 'Submit report', exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Report submitted' })).toBeVisible();
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'Administration', exact: true }).click();
    const ops = page.locator('.operations');
    await expect(ops.getByText('PostgreSQL: Connected', { exact: true })).toBeVisible();
    await ops.getByRole('tab', { name: 'Moderation', exact: true }).click();
    const report = ops.locator('.report-card').filter({ hasText: image.id });
    await expect(report).toBeVisible();
    await report.getByRole('button', { name: 'Block image', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'Block reported image?' });
    await dialog
      .getByLabel('Reason', { exact: true })
      .fill('Confirmed browser fixture takedown ' + image.id);
    await dialog.getByRole('button', { name: 'Confirm action', exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(report).toHaveCount(0);
    expect((await request.get('/i/' + image.id + '.png')).status()).toBe(404);
    await ops.getByRole('textbox', { name: 'Search moderated images' }).fill(image.id);
    await ops.getByRole('button', { name: 'Search', exact: true }).click();
    let row = ops.locator('.ops-row').filter({ hasText: title });
    await expect(row.getByText('Blocked', { exact: true })).toBeVisible();
    await row.getByRole('button', { name: 'Inspect', exact: true }).click();
    dialog = page.getByRole('dialog', { name: title });
    await expect(dialog.locator('img')).toBeVisible();
    await expect
      .poll(() => dialog.locator('img').evaluate((img: HTMLImageElement) => img.naturalWidth))
      .toBeGreaterThan(0);
    await dialog.getByRole('button', { name: 'Close dialog' }).click();
    await row.getByRole('button', { name: 'Release', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'Release this image?' });
    await dialog
      .getByLabel('Reason', { exact: true })
      .fill('Review complete; restore browser fixture.');
    await dialog.getByRole('button', { name: 'Confirm action', exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(row.getByText('Available', { exact: true })).toBeVisible();
    expect((await request.get('/i/' + image.id + '.png')).ok()).toBeTruthy();
    await ops.getByRole('tab', { name: 'Audit & logs', exact: true }).click();
    await ops
      .getByRole('textbox', { name: 'Search audit log' })
      .fill('Confirmed browser fixture takedown ' + image.id);
    await ops.getByRole('button', { name: 'Search', exact: true }).click();
    await expect(
      ops.locator('.ops-row').filter({ hasText: 'Confirmed browser fixture takedown ' + image.id })
    ).toBeVisible();
    await ops.getByRole('tab', { name: 'Workers & jobs', exact: true }).click();
    await expect(ops.getByText('Responding', { exact: true }).first()).toBeVisible();
    await chooseOption(ops.getByRole('combobox', { name: 'Processing job status' }), 'done');
    await expect(ops.locator('.ops-row').filter({ hasText: 'thumbnail' }).first()).toBeVisible();
    await ops.getByRole('tab', { name: 'System', exact: true }).click();
    await ops.getByRole('button', { name: 'Clear cache', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'Clear transformation cache?' });
    await dialog.getByRole('button', { name: 'Confirm action' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(
      page.getByText('Administrative action completed', { exact: true }).last()
    ).toBeVisible();
    await expect(page.locator('.toast')).toHaveCount(0, { timeout: 6500 });
    await ops.screenshot({
      path: '../test-results/operations-desktop.png',
      animations: 'disabled'
    });
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await ops.screenshot({ path: '../test-results/operations-mobile.png', animations: 'disabled' });
    expect(errors).toEqual([]);
  } finally {
    test.setTimeout(test.info().timeout + 10000);
    expect(
      (
        await request.delete('/api/v1/account', {
          headers: { Origin: origin },
          data: { confirmation: creds.email, password: creds.password }
        })
      ).ok()
    ).toBeTruthy();
  }
});
