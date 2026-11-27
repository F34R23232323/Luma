import { chooseOption } from './dropdown';
import { test, expect } from '@playwright/test';
import fs from 'node:fs';
import crypto from 'node:crypto';
const admin = JSON.parse(fs.readFileSync('../.data/test-account.json', 'utf8'));
const origin = process.env.TEST_WEB_URL || 'http://localhost:13001';
const ua =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/130.0.0.0 Safari/537.36';
test('dashboard uses real scoped metrics, country filters, CSV exports and persistent widget layouts', async ({
  page,
  request
}) => {
  test.setTimeout(65000);
  await request.post('/api/v1/auth/login', { headers: { Origin: origin }, data: admin });
  const policy = (await (await request.get('/api/v1/admin/policy')).json()).policy;
  const creds = {
    name: 'Casey Rivers',
    email: `analytics-${crypto.randomBytes(6).toString('hex')}@example.test`,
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
    expect(
      (
        await request.patch('/api/v1/admin/policy', {
          headers: { Origin: origin },
          data: { ...policy, analytics_geo: true }
        })
      ).ok()
    ).toBeTruthy();
    const folder = await (
      await page.request.post('/api/v1/folders', {
        headers: { Origin: origin },
        data: { name: 'Field notes' }
      })
    ).json();
    const images: { id: string }[] = [];
    for (const title of ['Coastal study', 'Evening light', 'Quiet corners', 'Morning notes']) {
      const response = await page.request.post(
        '/api/v1/upload?visibility=unlisted&folder=' + folder.id,
        {
          headers: { Origin: origin },
          multipart: {
            file: {
              name: title + '.png',
              mimeType: 'image/png',
              buffer: fs.readFileSync('tests/fixtures/viewer.png')
            }
          }
        }
      );
      expect(response.ok()).toBeTruthy();
      images.push(await response.json());
    }
    for (const image of images) {
      expect(
        (
          await request.get('http://localhost:18080/i/' + image.id + '.png', {
            headers: {
              'User-Agent': ua,
              'X-Forwarded-For': '2.125.160.216',
              Referer: 'https://journal.example.test/story?private=discard'
            }
          })
        ).ok()
      ).toBeTruthy();
    }
    for (let i = 0; i < 2; i++)
      expect(
        (
          await page.request.post('/api/v1/public/' + images[0].id + '/visit', {
            headers: { Origin: origin, 'User-Agent': ua }
          })
        ).status()
      ).toBe(204);
    expect(
      (
        await page.request.get('/i/' + images[0].id + '.png?download=true', {
          headers: { 'User-Agent': ua }
        })
      ).ok()
    ).toBeTruthy();
    expect(
      (
        await page.request.post('/api/v1/shares', {
          headers: { Origin: origin },
          data: { image_id: images[0].id, label: 'Journal image' }
        })
      ).ok()
    ).toBeTruthy();
    await expect
      .poll(async () => {
        const r = await (await page.request.get('/api/v1/analytics')).json();
        return r.current?.viewer_visits;
      })
      .toBe(2);
    await page.goto('/');
    await page
      .getByRole('navigation', { name: 'Main navigation' })
      .getByRole('button', { name: 'Dashboard', exact: true })
      .click();
    await expect(page.getByRole('heading', { name: 'Your space, at a glance.' })).toBeVisible();
    await expect(page.locator('[data-widget="overview"]')).toContainText('4');
    await expect(page.locator('[data-widget="audience"]')).toContainText('journal.example.test');
    await expect(page.getByRole('combobox', { name: 'Analytics scope' })).toHaveCount(0);
    const csv = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export analytics CSV' }).click();
    const file = await csv;
    const body = fs.readFileSync((await file.path())!, 'utf8');
    expect(body.startsWith('Time,requests,viewer_visits,downloads,bandwidth')).toBeTruthy();
    expect(body.split('\n').length).toBeGreaterThan(2);
    await chooseOption(page.getByRole('combobox', { name: 'Analytics folder' }), folder.id);
    await expect(page.locator('[data-widget="overview"]')).toContainText('4');
    await chooseOption(page.getByRole('combobox', { name: 'Analytics date range' }), '1');
    await expect(page.getByRole('combobox', { name: 'Analytics interval' })).toHaveText('Hourly');
    await page.getByRole('button', { name: /United Kingdom: 4 requests/ }).click();
    await expect(page.locator('.scope-tags')).toContainText('Country GB');
    await page.getByRole('button', { name: 'Clear country', exact: true }).click();
    await expect(page.locator('.scope-tags')).toHaveCount(0);
    await page
      .locator('[data-widget="popular"]')
      .getByRole('button', { name: 'Viewer visits', exact: true })
      .click();
    await page.locator('[data-widget="popular"] .rank-title').first().click();
    await expect(page.locator('.scope-tags')).toContainText('Image');
    await page
      .locator('.scope-tags')
      .getByRole('button', { name: /Image / })
      .click();
    await page.getByRole('button', { name: 'Customize', exact: true }).click();
    let dialog = page.getByRole('dialog', { name: 'Make room for what matters' });
    await dialog.getByRole('checkbox', { name: 'Around the world', exact: true }).uncheck();
    await dialog.getByRole('button', { name: 'Move Traffic over time up', exact: true }).click();
    await dialog.getByRole('button', { name: 'Save layout', exact: true }).click();
    await expect(page.locator('[data-widget="geography"]')).toHaveCount(0);
    await expect(page.locator('.dashboard-widget').first()).toHaveAttribute(
      'data-widget',
      'traffic'
    );
    await page.reload();
    await page
      .getByRole('navigation', { name: 'Main navigation' })
      .getByRole('button', { name: 'Dashboard', exact: true })
      .click();
    await expect(page.locator('[data-widget="geography"]')).toHaveCount(0);
    await expect(page.locator('.dashboard-widget').first()).toHaveAttribute(
      'data-widget',
      'traffic'
    );
    await page.getByRole('button', { name: 'Customize', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'Make room for what matters' });
    await dialog.getByRole('button', { name: 'Restore defaults', exact: true }).click();
    await dialog.getByRole('button', { name: 'Save layout', exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText('Dashboard layout saved', { exact: true }).last()).toBeVisible();
    await expect(page.locator('.toast')).toHaveCount(0, { timeout: 6500 });
    await page.screenshot({
      path: '../test-results/dashboard-desktop.png',
      fullPage: true,
      animations: 'disabled'
    });
    await page.setViewportSize({ width: 390, height: 844 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page.screenshot({
      path: '../test-results/dashboard-mobile.png',
      fullPage: true,
      animations: 'disabled'
    });
    expect(errors).toEqual([]);
  } finally {
    test.setTimeout(test.info().timeout + 10000);
    await request.patch('/api/v1/admin/policy', { headers: { Origin: origin }, data: policy });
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
