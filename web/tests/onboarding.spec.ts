import { chooseOption } from './dropdown';
import { test, expect, request } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { readFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve('..');
const base = 'http://localhost:13005';
test.describe('Fresh workspace', () => {
  test.beforeAll(() => {
    test.setTimeout(180000);
    execFileSync('python', ['tests/onboarding.py', '--prepare-browser'], {
      cwd: root,
      stdio: 'pipe',
      timeout: 170000
    });
  });
  test.afterAll(() => {
    test.setTimeout(90000);
    execFileSync('python', ['tests/onboarding.py', '--cleanup-browser'], {
      cwd: root,
      stdio: 'pipe',
      timeout: 85000
    });
  });
  test('all ten steps initialize real settings and export a working ShareX profile', async ({
    page
  }) => {
    test.setTimeout(90000);
    page.setDefaultTimeout(12000);
    const creds = JSON.parse(readFileSync(path.join(root, '.data/setup-browser.json'), 'utf8'));
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await page.goto(base);
    await page.getByLabel('Setup key', { exact: true }).fill(creds.setup_token);
    await page.getByRole('button', { name: 'Start setting up' }).click();
    await page.getByLabel('Application name', { exact: true }).fill('Northlight');
    await chooseOption(page.getByLabel('Default theme', { exact: true }), 'midnight');
    mkdirSync(path.join(root, 'test-results'), { recursive: true });
    await page.screenshot({
      path: path.join(root, 'test-results/setup-desktop.png'),
      fullPage: true
    });
    const next = () => page.getByRole('button', { name: 'Continue', exact: true }).click();
    await next();
    await page.getByLabel('Your name', { exact: true }).fill(creds.name);
    await page.getByLabel('Email address', { exact: true }).fill(creds.email);
    await page.getByLabel('Password', { exact: true }).fill(creds.password);
    await page.getByLabel('Confirm password', { exact: true }).fill(creds.password);
    await next();
    await expect(page.getByLabel('Public URL', { exact: true })).toHaveValue(base);
    await next();
    await expect(page.getByLabel('Storage provider', { exact: true })).toHaveText('Local filesystem or mounted NAS');
    await next();
    await page.getByLabel('Maximum image size (MiB)', { exact: true }).fill('2');
    await next();
    await chooseOption(page.getByLabel('New account registration', { exact: true }), 'invitation');
    await next();
    await expect(page.getByRole('checkbox', { name: /Verify new accounts/ })).toBeDisabled();
    await next();
    await chooseOption(page.getByLabel('Screenshot visibility', { exact: true }), 'unlisted');
    await next();
    await page.getByLabel('Default folder name', { exact: true }).fill('First ideas');
    await next();
    await expect(page.getByRole('button', { name: 'Create workspace' })).toBeEnabled();
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({
      path: path.join(root, 'test-results/setup-mobile.png'),
      fullPage: true
    });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)
    ).toBeTruthy();
    await page.getByRole('button', { name: 'Create workspace' }).click();
    await expect(page.getByRole('heading', { name: 'Your space is ready.' })).toBeVisible();
    const downloadEvent = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Download ShareX configuration' }).click();
    const download = await downloadEvent;
    const config = JSON.parse(readFileSync((await download.path())!, 'utf8'));
    expect(config.RequestURL).toBe(base + '/api/v1/upload');
    const client = await request.newContext();
    try {
      const response = await client.post(config.RequestURL, {
        headers: config.Headers,
        multipart: {
          file: {
            name: 'setup.png',
            mimeType: 'image/png',
            buffer: Buffer.from(
              'iVBORw0KGgoAAAANSUhEUgAAAHgAAABQCAIAAABd+SbeAAAAzElEQVR4nO3QQRHAIADAMMDjHKATbVOx8liioNf57DP43rod8BdGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOiI0RGjI0ZHjI4YHTE6YnTE6IjREaMjRkeMjhgdMTpidMToiNERoyNGR4yOGB0xOmJ0xOjIC/rhAhfxj1+6AAAAAElFTkSuQmCC',
              'base64'
            )
          }
        }
      });
      expect(response.ok()).toBeTruthy();
      const upload = await response.json();
      expect((await client.get(upload.url)).ok()).toBeTruthy();
      await page.getByRole('button', { name: 'Open my workspace' }).click();
      await expect(page.getByRole('heading', { name: 'Your creative space.', exact: true })).toBeVisible();
      const status = await (await page.request.get(base + '/api/v1/auth/status')).json();
      expect(status.initialized).toBeTruthy();
      expect(status.registration).toBe('invitation');
      expect(status.max_upload_size).toBe(2097152);
      expect(status.name).toBe('Northlight');
      const folders = await (await page.request.get(base + '/api/v1/folders')).json();
      expect(folders.some((f: { name: string }) => f.name === 'First ideas')).toBeTruthy();
      expect(errors).toEqual([]);
    } finally {
      await client.dispose();
    }
  });
});
