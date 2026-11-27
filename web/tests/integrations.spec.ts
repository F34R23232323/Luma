import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
test('webhooks deliver real events and notification preferences persist', async ({
  page,
  request
}) => {
  test.setTimeout(75000);
  page.setDefaultTimeout(10000);
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const creds = {
    name: 'Integration browser',
    email: `integrations-${crypto.randomBytes(6).toString('hex')}@example.test`,
    password: crypto.randomBytes(24).toString('hex'),
    role: 'user'
  };
  expect(
    (await request.post('/api/v1/admin/users', { headers: { Origin: origin }, data: creds })).ok()
  ).toBeTruthy();
  await page.request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: creds });
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  try {
    await page.goto('/');
    await page.getByRole('button', { name: 'Integrations', exact: true }).click();
    await page.getByRole('button', { name: 'New webhook', exact: true }).click();
    let dialog = page.getByRole('dialog', { name: 'Create an outgoing webhook' });
    await dialog.getByLabel('Name', { exact: true }).fill('Browser receiver');
    await dialog
      .getByLabel('Endpoint URL')
      .fill('http://receiver.public.test/receive/browser-' + Date.now());
    await dialog.getByRole('button', { name: 'Create webhook', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'Save your signing secret' });
    await expect(dialog.locator('code')).not.toBeEmpty();
    const first = await dialog.locator('code').textContent();
    await dialog.getByRole('button', { name: 'I saved the secret' }).click();
    const card = page.locator('.hook-card').filter({ hasText: 'Browser receiver' });
    await card.getByRole('button', { name: 'Send test', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'Deliveries · Browser receiver' });
    await expect
      .poll(async () => {
        await dialog.getByRole('button', { name: 'Refresh deliveries' }).click();
        return await dialog.locator('.status-pill').allTextContents();
      })
      .toContain('done');
    await expect(dialog.getByText(/HTTP 204/)).toBeVisible();
    await dialog.getByRole('button', { name: 'Close dialog' }).click();
    await card.getByRole('button', { name: 'Rotate secret', exact: true }).click();
    await page
      .getByRole('dialog', { name: 'Rotate the signing secret?' })
      .getByRole('button', { name: 'Confirm', exact: true })
      .click();
    dialog = page.getByRole('dialog', { name: 'Save your signing secret' });
    await expect(dialog.locator('code')).not.toHaveText(first!);
    await dialog.getByRole('button', { name: 'I saved the secret' }).click();
    await card.getByRole('switch', { name: 'Enable Browser receiver', exact: true }).click();
    await expect(card.getByRole('button', { name: 'Send test' })).toBeDisabled();
    await card.getByRole('switch', { name: 'Enable Browser receiver', exact: true }).click();
    await page.getByRole('button', { name: /^Notifications/ }).click();
    dialog = page.getByRole('dialog', { name: 'Your notifications' });
    await dialog.getByRole('button', { name: 'Preferences', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'Notification preferences' });
    await dialog.getByLabel('Upload confirmations').check();
    await dialog.getByRole('button', { name: 'Save preferences' }).click();
    dialog = page.getByRole('dialog', { name: 'Your notifications' });
    await dialog.getByRole('button', { name: 'Close dialog' }).click();
    const upload = await page.request.post('/api/v1/upload', {
      headers: { Origin: origin },
      multipart: {
        file: {
          name: 'Browser notification.png',
          mimeType: 'image/png',
          buffer: fs.readFileSync('tests/fixtures/viewer.png')
        }
      }
    });
    expect(upload.ok()).toBeTruthy();
    await page.getByRole('button', { name: /^Notifications/ }).click();
    dialog = page.getByRole('dialog', { name: 'Your notifications' });
    await expect(dialog.getByText('Image uploaded', { exact: true })).toBeVisible();
    await expect(dialog.locator('.notice.unread')).toHaveCount(1);
    await dialog.getByRole('button', { name: 'Mark all read' }).click();
    await expect(dialog.locator('.notice.unread')).toHaveCount(0);
    await dialog.getByRole('button', { name: /Dismiss notification/ }).click();
    await expect(dialog.getByText('All caught up.')).toBeVisible();
    await dialog.getByRole('button', { name: 'Close dialog' }).click();
    await expect(page.locator('.toast')).toHaveCount(0, { timeout: 6500 });
    await page.screenshot({
      path: '../test-results/integrations-desktop.png',
      animations: 'disabled'
    });
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page.screenshot({
      path: '../test-results/integrations-mobile.png',
      animations: 'disabled'
    });
    await page.getByRole('button', { name: /^Notifications/ }).click();
    await page
      .getByRole('dialog', { name: 'Your notifications' })
      .getByRole('button', { name: 'Preferences', exact: true })
      .click();
    await expect(
      page
        .getByRole('dialog', { name: 'Notification preferences' })
        .getByLabel('Upload confirmations')
    ).toBeChecked();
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
