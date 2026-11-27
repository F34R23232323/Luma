import { test, expect } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import crypto from 'node:crypto';

test('custom error pages have distinct illustrations, real status codes and mobile navigation', async ({ page, request }) => {
  test.setTimeout(60000);
  const errors: string[] = [], violations: string[] = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.exposeFunction('recordCspViolation', (value: string) => violations.push(value));
  await page.addInitScript(() => document.addEventListener('securitypolicyviolation', e => {
    (window as unknown as { recordCspViolation: (v: string) => void }).recordCspViolation(e.violatedDirective);
  }));
  const cases: [string, number][] = ['400','401','403','404','410','413','415','429','500','502','503'].map(v => [v, Number(v)]);
  cases.push(['offline',503],['private',401],['password',401],['quota',413],['upload-failed',400]);
  const arts = new Set<string>();
  for (const [kind, code] of cases) {
    const response = await page.goto('/status/' + kind);
    expect(response?.status()).toBe(code);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    expect(await page.locator('meta[name=robots]').getAttribute('content')).toBe('noindex');
    arts.add(await page.locator('.status-art svg').innerHTML());
    expect(await page.getByRole('link', { name: /Back to your workspace|Sign in/, exact: true }).getAttribute('href')).toBe('/');
  }
  expect(arts.size).toBe(cases.length);
  await page.goto('/status/404');
  await page.screenshot({ path: '../test-results/status-desktop.png', fullPage: true });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/status/quota');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBeTruthy();
  expect(await page.locator('.status-art .floating').evaluate(el => getComputedStyle(el).animationName)).toBe('none');
  await page.screenshot({ path: '../test-results/status-mobile.png', fullPage: true });
  const apiError = await request.get('/api/v1/not-a-route');
  expect(apiError.status()).toBe(404); expect(apiError.headers()['content-type']).toContain('application/json'); expect((await apiError.json()).success).toBeFalsy();
  expect(errors).toEqual([]); expect(violations).toEqual([]);
});

test('a disconnected API produces a custom HTML page and structured API errors', async ({ page, request }) => {
  test.setTimeout(45000);
  const name = 'luma-outage-test-' + crypto.randomBytes(5).toString('hex');
  try {
    execFileSync('docker', ['run', '-d', '--name', name, '-p', '127.0.0.1:13006:3000', '-e', 'API_URL=http://127.0.0.1:1', '-e', 'ORIGIN=http://localhost:13006', 'luma-web'], { stdio: 'pipe' });
    await expect.poll(async () => { try { return (await request.get('http://localhost:13006/', { headers: { Accept: 'text/html' } })).status(); } catch { return 0; } }, { timeout: 15000 }).toBe(503);
    const response = await page.goto('http://localhost:13006/');
    expect(response?.status()).toBe(503); await expect(page.getByRole('heading', { name: 'A little time to refocus.' })).toBeVisible();
    expect(response?.headers()['content-security-policy']).toContain("frame-ancestors 'none'");
    const api = await request.get('http://localhost:13006/api/v1/auth/status');
    expect(api.status()).toBe(503); expect(api.headers()['content-type']).toContain('application/json'); expect((await api.json()).success).toBeFalsy();
  } finally { execFileSync('docker', ['rm', '-f', name], { stdio: 'pipe' }); }
});
