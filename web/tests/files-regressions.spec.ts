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
  await expect(page.getByLabel('Code source')).toContainText('export const greeting');
  await page.setViewportSize({ width: 390, height: 844 });
  // The virtualized editor measures wrapped lines once it enters the viewport.
  await page.locator('.cm-editor').scrollIntoViewIfNeeded();
  await expect(page.locator('.highlight .hljs-keyword').first()).toBeVisible();
  await expect
    .poll(async () => {
      const gutter = await page
        .locator('.cm-lineNumbers .cm-gutterElement')
        .filter({ hasText: /^2$/ })
        .boundingBox();
      const line = await page.locator('.cm-line').nth(1).boundingBox();
      return Math.abs(gutter!.y - line!.y);
    })
    .toBeLessThan(2);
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
  await expect(page.getByLabel('Code source')).toContainText('export const greeting');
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
  const shared = page.getByLabel('Shared code');
  const original = await shared.textContent();
  await shared.focus();
  await shared.press('x');
  await expect(shared).toHaveText(original || '');
  await expect(page.locator('.cm-lineNumbers .cm-gutterElement').filter({ hasText: /^1$/ })).toBeVisible();
  await page.screenshot({
    path: '../docs/screenshots/shared-code.png',
    fullPage: true,
    animations: 'disabled'
  });
  expect(errors).toEqual([]);
});

test('editor line numbers, wrapping, editing shortcuts and search', async ({ page }) => {
  const errors = await mock(page);
  await page.goto('/workspace/files');
  await page.getByRole('button', { name: 'New code paste' }).click();
  const source = page.getByLabel('Code source');
  await expect(page.locator('.cm-editor')).toBeVisible();
  await source.fill('const first = 1;\nconst second = 2;\nconst third = 3;');
  await source.press('Control+Home');
  await expect(page.getByRole('button', { name: 'Ln 1, Col 1', exact: true })).toBeVisible();
  await expect(
    page.locator('.cm-lineNumbers .cm-gutterElement').filter({ hasText: /^3$/ })
  ).toBeVisible();
  await source.press('Tab');
  await expect
    .poll(() => source.locator('.cm-line').first().textContent())
    .toMatch(/^  const first/);
  await page.getByRole('button', { name: 'Undo edit', exact: true }).click();
  await expect.poll(() => source.locator('.cm-line').first().textContent()).toMatch(/^const first/);
  await page.getByRole('button', { name: 'Redo edit', exact: true }).click();
  await expect
    .poll(() => source.locator('.cm-line').first().textContent())
    .toMatch(/^  const first/);
  await source.press('Shift+Tab');
  await expect.poll(() => source.locator('.cm-line').first().textContent()).toMatch(/^const first/);
  await source.press('End');
  await source.press('Enter');
  await source.press('u');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await source.press('Control+f');
  await page.getByRole('textbox', { name: 'Find', exact: true }).fill('second');
  await page.getByRole('textbox', { name: 'Find', exact: true }).press('Enter');
  await expect(page.locator('.cm-searchMatch')).toHaveCount(1);
  await page.getByRole('textbox', { name: 'Replace', exact: true }).fill('renamed');
  await page.getByRole('textbox', { name: 'Replace', exact: true }).press('Tab');
  await page.getByRole('button', { name: 'replace all', exact: true }).click();
  await expect(source).toContainText('const renamed');
  await page.getByRole('textbox', { name: 'Find', exact: true }).press('Escape');
  await page.setViewportSize({ width: 390, height: 844 });
  await source.fill('// ' + 'wrapped words '.repeat(30) + '\nconst next = 2;');
  const number = page.locator('.cm-lineNumbers .cm-gutterElement').filter({ hasText: /^2$/ });
  await expect(number).toBeVisible();
  const wrappedTop = (await number.boundingBox())!.y;
  const line2 = page.locator('.cm-line').filter({ hasText: 'const next' });
  expect(Math.abs((await line2.boundingBox())!.y - wrappedTop)).toBeLessThan(2);
  await page.getByLabel('Wrap', { exact: true }).uncheck();
  await expect(number).toBeVisible();
  await expect.poll(async () => (await number.boundingBox())!.y).toBeLessThan(wrappedTop);
  await page.getByLabel('Wrap', { exact: true }).check();
  await source.fill(
    Array.from({ length: 150 }, (_, i) => `const line${i + 1} = ${i + 1};`).join('\n')
  );
  await source.press('Control+End');
  await expect(page.getByRole('button', { name: /Ln 150, Col/ })).toBeVisible();
  await expect(
    page.locator('.cm-lineNumbers .cm-gutterElement').filter({ hasText: /^150$/ })
  ).toBeVisible();
  await page.getByRole('button', { name: /Ln 150, Col/ }).click();
  await page.locator('.cm-goto-line input').fill('2');
  await page.locator('.cm-goto-line input').press('Enter');
  await expect(page.getByRole('button', { name: 'Ln 2, Col 1', exact: true })).toBeVisible();
  await page.getByRole('combobox', { name: 'Size', exact: true }).selectOption('18');
  await expect
    .poll(() => page.locator('.cm-editor').evaluate((el) => getComputedStyle(el).fontSize))
    .toBe('18px');
  await source.focus();
  await source.press('Escape');
  await source.press('Tab');
  await expect(source).not.toBeFocused();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(errors).toEqual([]);
});
