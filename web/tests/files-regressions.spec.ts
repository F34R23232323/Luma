import { test, expect, type Page } from '@playwright/test';
const saved = {
  id: '11111111-1111-4111-8111-111111111111',
  filename: 'example.ts',
  mime: 'text/plain; charset=utf-8',
  kind: 'code',
  size: 40,
  shared: false,
  share_expires_at: null,
  created_at: '2026-12-04T12:00:00Z'
};
async function mock(page: Page) {
  let exists = false,
    shared = false,
    revoked = false;
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.route('**/api/v1/**', async (route) => {
    const u = new URL(route.request().url()),
      p = u.pathname.replace('/api/v1', ''),
      method = route.request().method();
    let data: unknown = [];
    if (p === '/branding') return route.fulfill({ status: 503, json: {} });
    if (p === '/auth/status')
      data = {
        initialized: true,
        name: 'Luma',
        accent: '#b7a1ff',
        max_upload_size: 20971520,
        announcements: []
      };
    else if (p === '/auth/me')
      data = {
        id: 'owner',
        name: 'Demo creator',
        email: 'creator@example.test',
        role: 'admin',
        quota: 1073741824,
        settings: {},
        permissions: ['*']
      };
    else if (p === '/stats')
      data = {
        summary: { images: 0, storage: 0, favorites: 0, trash: 0 },
        quota: 1073741824,
        history: [],
        formats: [],
        sources: [],
        activity: []
      };
    else if (p === '/images') data = { images: [], total: 0 };
    else if (p === '/notifications') data = { notifications: [], unread: 0 };
    else if (p === '/files' && method === 'POST') {
      expect(route.request().postDataBuffer()?.toString()).toContain('export const greeting');
      exists = true;
      data = { id: saved.id };
    } else if (p === '/files') data = { files: exists ? [{ ...saved, shared }] : [], more: false };
    else if (p === `/files/${saved.id}/share`) {
      shared = method === 'POST';
      revoked = !shared;
      data = shared ? { url: `${u.origin}/file/${saved.id}#${'a'.repeat(64)}` } : { success: true };
    } else if (p === `/files/${saved.id}`) {
      if (u.searchParams.has('token') && revoked)
        return route.fulfill({ status: 404, json: { error: 'Not found' } });
      data = { ...saved, shared };
    } else if (p.endsWith('/content'))
      return route.fulfill({
        contentType: 'text/plain',
        body: 'export const greeting = "Hello, world!";'
      });
    await route.fulfill({ json: data });
  });
  return errors;
}
test('code studio diagnoses syntax, highlights safely and preserves drafts', async ({ page }) => {
  const errors = await mock(page);
  await page.goto('/workspace/files');
  await page.getByRole('button', { name: 'New code paste' }).click();
  await page.getByLabel('Paste filename').fill('example.ts');
  await page.getByLabel('Code source').fill('export const broken = ;');
  await expect(page.getByRole('button', { name: /Line 1:/ })).toBeVisible();
  await page.getByRole('button', { name: /Line 1:/ }).click();
  await expect(page.getByLabel('Code source')).toBeFocused();
  await page.getByLabel('Code source').fill('export const greeting = "Hello, world!";');
  await expect(page.locator('.diagnostic')).toHaveCount(0);
  await expect(page.locator('.highlight .hljs-keyword').first()).toBeVisible();
  await page.getByRole('combobox', { name: 'Theme', exact: true }).selectOption('paper');
  await expect(page.locator('.code-studio')).toHaveClass(/paper/);
  await page.getByLabel('Paste filename').fill('sample.json');
  await page.getByLabel('Code source').fill('{"broken": }');
  await expect(page.locator('.diagnostic')).toHaveCount(1);
  await page.getByLabel('Paste filename').fill('sample.py');
  await page.getByLabel('Code source').fill('def greet():\n    return "hello"');
  await expect(
    page.getByText('No syntax checker for this language. Highlighting is not validation.')
  ).toBeVisible();
  await page.getByLabel('Paste filename').fill('sample.strange-extension');
  await page.getByLabel('Code source').fill('<img src=x onerror="window.pwned=true">');
  await expect(page.locator('.highlight')).toContainText('<img');
  await expect(page.locator('.highlight img')).toHaveCount(0);
  await page.getByLabel('Paste filename').fill('example.ts');
  await page.getByLabel('Code source').fill('export const greeting = "Hello, world!";');
  await page.getByRole('combobox', { name: 'Theme', exact: true }).selectOption('ink');
  await expect(page.locator('.highlight .hljs-keyword').first()).toBeVisible();
  await page.getByLabel('Code source').fill(`// Small ideas deserve a good home.
interface Snippet {
  title: string;
  language: string;
  private: boolean;
}

export const greeting: Snippet = {
  title: "Hello, Luma",
  language: "TypeScript",
  private: true
};`);
  await expect(page.locator('.highlight .hljs-keyword').first()).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({
    path: '../docs/screenshots/code-studio.png',
    fullPage: true,
    animations: 'disabled'
  });
  await page.getByRole('button', { name: 'Files & media', exact: true }).click();
  await page.getByRole('button', { name: 'Code studio', exact: true }).click();
  await expect(page.getByLabel('Code source')).toHaveValue(/export const greeting/);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.locator('.highlight .hljs-keyword').first()).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, 0));
  await expect
    .poll(() => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
    .toBe(true);
  await page.screenshot({
    path: '../docs/screenshots/code-studio-mobile.png',
    fullPage: true,
    animations: 'disabled'
  });
  expect(errors).toEqual([]);
});
test('private paste save, link rotation, public view and revocation', async ({ page }) => {
  const errors = await mock(page);
  await page.goto('/workspace/files');
  await page.getByRole('button', { name: 'New code paste' }).click();
  await page.getByLabel('Paste filename').fill('example.ts');
  await page.getByLabel('Code source').fill('export const greeting = "Hello, world!";');
  await page.getByRole('button', { name: 'Save private paste' }).click();
  await expect(page.getByRole('heading', { name: 'Only you can access this file' })).toBeVisible();
  await page.getByRole('button', { name: 'Edit as new paste' }).click();
  await expect(page.getByLabel('Code source')).toHaveValue(/export const greeting/);
  await expect(page.getByText(/Editing a new copy/)).toBeVisible();
  await page.getByRole('button', { name: 'Files & media', exact: true }).click();
  await page.getByRole('button', { name: 'Create share link' }).click();
  const link = await page.getByLabel('Share link', { exact: true }).inputValue();
  expect(link).toContain('#');
  await page.getByRole('button', { name: 'Replace share link' }).click();
  await expect(page.getByLabel('Share link', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Revoke link' }).click();
  await expect(page.getByLabel('Share link', { exact: true })).toHaveCount(0);
  await page.goto(link);
  await expect(page.getByRole('heading', { name: 'This file is unavailable.' })).toBeVisible();
  expect(errors).toEqual([]);
});
test('shared code renders safely without the workspace shell', async ({ page }) => {
  const errors = await mock(page);
  await page.goto(`/file/${saved.id}#${'a'.repeat(64)}`);
  await expect(page.locator('.highlight .hljs-keyword').first()).toBeVisible();
  await expect(page.getByRole('link', { name: 'Download example.ts' })).toHaveAttribute(
    'href',
    /download=true/
  );
  await expect(page.getByLabel('Code source')).toHaveCount(0);
  await page.screenshot({
    path: '../docs/screenshots/shared-code.png',
    fullPage: true,
    animations: 'disabled'
  });
  expect(errors).toEqual([]);
});
