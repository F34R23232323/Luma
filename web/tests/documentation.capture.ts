import { test, expect, type Page } from '@playwright/test';
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs';
// Plain JS fixtures are also consumed by the Node preview server.
import { responseFor, images, artwork } from './preview-data.mjs';

const output = '../docs/screenshots';
test('capture the public documentation tour with synthetic data', async ({ page, browser }) => {
  mkdirSync(output, { recursive: true });
  const errors: string[] = [];
  const unknown = new Set<string>();
  const captures: { file: string; title: string }[] = [];
  page.setDefaultTimeout(15000);
  await page.clock.setFixedTime(new Date('2026-11-27T12:00:00Z'));
  let mode = 'workspace';
  page.on('pageerror', (e) => errors.push(e.message));
  const raster = await browser.newPage({
    viewport: { width: 1200, height: 800 },
    deviceScaleFactor: 1
  });
  await raster.setViewportSize({ width: 512, height: 512 });
  await raster.setContent(
    `<style>html,body{margin:0;background:transparent}</style>${readFileSync('static/favicon.svg', 'utf8').replace('<svg', '<svg width="512" height="512"')}`
  );
  if (process.env.LUMA_DOCS_GALLERY_ONLY !== '1')
    await raster.screenshot({ path: '../docs/assets/logo.png', omitBackground: true });
  await raster.setViewportSize({ width: 1200, height: 800 });
  const media: Buffer[] = [];
  for (let i = 0; i < images.length; i++) {
    await raster.setContent(`<style>html,body{margin:0;overflow:hidden}</style>${artwork(i)}`);
    media.push(await raster.screenshot());
  }
  await raster.close();
  await page.route(/\/api\/v1\//, async (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname.replace('/api/v1', '');
    if (path === '/auth/me' && mode === 'login')
      return route.fulfill({ status: 401, json: { error: 'Sign in required' } });
    if (path === '/openapi.json')
      return route.fulfill({ json: JSON.parse(readFileSync('../api/openapi.json', 'utf8')) });
    const data = responseFor(path, url.searchParams, mode);
    if (data === undefined) {
      unknown.add(path);
      console.log('Missing preview fixture:', path);
    }
    return route.fulfill({
      status: data === undefined ? 404 : 200,
      json: data ?? { error: 'Unknown documentation fixture' }
    });
  });
  await page.route(/\/(i|t)\//, (route) => {
    const match = images.findIndex((i: { id: string }) => route.request().url().includes(i.id));
    return route.fulfill({ body: media[Math.max(0, match)], contentType: 'image/png' });
  });
  async function shot(file: string, title: string, locator?: ReturnType<Page['locator']>) {
    await page.waitForLoadState('networkidle');
    if (['library', 'library-list', 'library-filters', 'favorites', 'trash', 'mobile-library'].includes(file))
      await expect(page.locator('.skeleton-grid')).toHaveCount(0);
    await page.evaluate(() => document.fonts.ready);
    if (locator) await locator.scrollIntoViewIfNeeded();
    await expect
      .poll(
        () =>
          page.evaluate(
            () =>
              [...document.images].filter((i) => {
                const r = i.getBoundingClientRect();
                return (
                  i.checkVisibility({ visibilityProperty: true }) &&
                  r.width > 0 &&
                  r.height > 0 &&
                  r.bottom > 0 &&
                  r.top < innerHeight &&
                  r.right > 0 &&
                  r.left < innerWidth &&
                  (!i.complete || !i.naturalWidth)
                );
              }).length
          ),
        { message: `${title}: visible images loaded`, timeout: 15000 }
      )
      .toBe(0);
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1),
      `${title}: horizontal overflow`
    ).toBe(true);
    await page.screenshot({ path: `${output}/${file}.png`, animations: 'disabled' });
    captures.push({ file: `${file}.png`, title });
    expect(errors, `${title}: browser errors`).toEqual([]);
  }
  async function nav(name: string) {
    const open = page.getByRole('button', { name: 'Open navigation', exact: true });
    if (await open.isVisible()) await open.click();
    await page
      .getByRole('complementary')
      .getByRole('button', { name: new RegExp(`^${name}( \\d+)?$`) })
      .click();
    await page.waitForLoadState('networkidle');
    await page.evaluate(() => {
      document.querySelector('main')?.scrollTo(0, 0);
      document.querySelector('aside.sidebar')?.scrollTo(0, 0);
      window.scrollTo(0, 0);
    });
  }
  await page.goto('/');
  await expect(
    page.getByRole('button', { name: 'Open Violet horizon', exact: true })
  ).toBeVisible();
  await shot('library', 'Image library');
  await page.getByRole('button', { name: 'List view', exact: true }).click();
  await shot('library-list', 'List layout');
  await page.getByRole('button', { name: 'Masonry view', exact: true }).click();
  await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await shot('library-filters', 'Search and filters');
  await page.getByRole('button', { name: 'Filters', exact: true }).click();
  if (process.env.LUMA_DOCS_GALLERY_ONLY === '1') {
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.evaluate(() => { document.documentElement.dataset.motion = 'full'; });
    await page.locator('.quick-upload').hover();
    await shot('workspace-motion', 'Upload illustration interaction');
    await page.getByRole('button', { name: 'New folder', exact: true }).click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await shot('dialog-motion', 'Workspace dialog');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.evaluate(() => { document.documentElement.dataset.motion = 'off'; });
    await page
      .getByRole('navigation', { name: 'Folders', exact: true })
      .getByRole('button', { name: /Screenshots/ })
      .click();
    await expect(page.locator('.media-card')).not.toHaveCount(0);
    await shot('folder-images', 'Images inside a folder');
    await page.goto('/');
    await page.setViewportSize({ width: 390, height: 844 });
    await shot('mobile-library', 'Mobile library');
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.evaluate(() => { document.documentElement.dataset.theme = 'light'; });
    await shot('library-light', 'Light theme library');
    return;
  }
  await page.getByRole('button', { name: 'Select Violet horizon', exact: true }).click();
  await page.getByRole('button', { name: 'Bulk tools', exact: true }).click();
  await shot('bulk-tools', 'Bulk tools');
  await page.keyboard.press('Escape');
  await page.goto('/');
  await page.waitForLoadState('networkidle');
  for (const name of [
    'Dashboard',
    'Favorites',
    'Folders',
    'Collections',
    'Shared links',
    'ShareX integration',
    'Analytics',
    'Integrations',
    'Upload requests',
    'Trash',
    'Settings'
  ]) {
    await nav(name);
    await shot(name.toLowerCase().replaceAll(' ', '-'), name);
  }
  for (const name of [
    'AMOLED Black',
    'Arctic',
    'Obsidian',
    'Aurora',
    'Purple Glass',
    'Ocean',
    'Light',
    'System Default'
  ]) {
    await page.getByRole('button', { name, exact: true }).click();
    await shot('theme-' + name.toLowerCase().replaceAll(' ', '-'), `${name} theme`);
  }
  await page.getByRole('button', { name: 'Midnight', exact: true }).click();
  await page.getByRole('button', { name: 'Account', exact: true }).click();
  await shot('account', 'Account and sessions');
  await shot(
    'account-security',
    'Passkeys, two-factor authentication and API tokens',
    page.getByRole('heading', { name: /Two-factor authentication/ })
  );
  await page.getByRole('button', { name: 'Storage', exact: true }).click();
  await shot('storage', 'Storage usage');
  await page.getByRole('button', { name: 'Administration', exact: true }).click();
  await expect(page.getByText('Database & Redis connected', { exact: true })).toBeVisible();
  await shot('administration', 'Administration');
  for (const name of ['System', 'Moderation', 'Workers & jobs', 'API tokens', 'Audit & logs']) {
    const tab = page.getByRole('tab', { name, exact: true });
    await tab.click();
    await shot(
      'admin-' + name.toLowerCase().replaceAll(' & ', '-').replaceAll(' ', '-'),
      name,
      tab
    );
  }
  // Sections on the same administration page, captured at their actual scroll position.
  for (const [file, text] of [
    ['branding', 'Application branding'],
    ['domains', 'Delivery domains'],
    ['policy', 'Registration & account policies'],
    ['roles', 'Roles & permissions']
  ] as const) {
    const heading = page.getByRole('heading', { name: text, exact: true });
    if (await heading.count()) await shot(file, text, heading);
  }
  await nav('Image editor');
  await page
    .getByLabel('Open image file', { exact: true })
    .setInputFiles({ name: 'violet-horizon.png', mimeType: 'image/png', buffer: media[0] });
  await expect(page.getByLabel('Image editing canvas', { exact: true })).toBeVisible();
  const bounds = await page.getByLabel('Image editing canvas', { exact: true }).boundingBox();
  if (bounds) {
    await page.mouse.move(bounds.x + bounds.width * 0.15, bounds.y + bounds.height * 0.65);
    await page.mouse.down();
    await page.mouse.move(bounds.x + bounds.width * 0.55, bounds.y + bounds.height * 0.85, {
      steps: 8
    });
    await page.mouse.up();
  }
  await shot('image-editor', 'Browser image editor');
  await nav('Compressor');
  await page
    .getByLabel('Choose images to compress')
    .setInputFiles(
      media
        .slice(0, 3)
        .map((buffer, i) => ({ name: `artwork-${i + 1}.png`, mimeType: 'image/png', buffer }))
    );
  await page.getByRole('button', { name: 'Compress all (3)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toHaveCount(3);
  await shot('compressor', 'Browser-local image and GIF compressor');
  await nav('Media library');
  await page.getByRole('button', { name: 'Open Violet horizon', exact: true }).click();
  await shot('viewer', 'Image viewer and transforms');
  await page
    .locator('.inspector-tabs')
    .getByRole('button', { name: 'Details', exact: true })
    .click();
  await shot('image-details', 'Image metadata, tags and ratings');
  await page.locator('.inspector-tabs').getByRole('button', { name: 'Share', exact: true }).click();
  await shot('image-sharing', 'Direct links and sharing');
  await page.getByRole('button', { name: 'Create a protected link', exact: true }).click();
  await shot('protected-link', 'Passwords, expiry and access limits');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Version history', exact: true }).click();
  await shot('versions', 'Image version history');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Edit image', exact: true }).click();
  await shot('layer-editor', 'Layers and image editing');
  await page.keyboard.press('Escape');
  await page.goto('/');
  await nav('ShareX integration');
  await page.getByRole('button', { name: 'Configure', exact: true }).click();
  await shot('sharex-profile', 'ShareX upload profile');
  await page.locator('summary').filter({ hasText: 'Automatic routing' }).click();
  await shot('sharex-routing', 'ShareX routing rules', page.locator('.routing-rule').first());
  // Fresh navigation closes any viewer/editor state without mutating production data.
  await page.goto('/');
  await page.waitForLoadState('networkidle');
  await page
    .getByRole('button', { name: /^Upload media/ })
    .first()
    .click();
  await shot('uploads', 'Upload queue and defaults');
  await page.keyboard.press('Escape');
  await page.goto('/');
  await page.waitForLoadState('networkidle');
  await page.getByRole('button', { name: /Notifications/ }).click();
  await shot('notifications', 'Notifications');
  await page.goto('/');
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForLoadState('networkidle');
  await shot('mobile-library', 'Mobile library');
  await nav('Image editor');
  await page
    .getByLabel('Open image file', { exact: true })
    .setInputFiles({ name: 'violet-horizon.png', mimeType: 'image/png', buffer: media[0] });
  await expect(page.getByLabel('Image editing canvas', { exact: true })).toBeVisible();
  await shot('mobile-editor', 'Mobile image editor');
  await nav('Compressor');
  await shot('mobile-compressor', 'Mobile image and GIF compressor');
  await page.setViewportSize({ width: 1440, height: 960 });
  for (const [path, file, title] of [
    ['/explore', 'explore', 'Community Explore'],
    ['/guest', 'guest-upload', 'Guest uploads'],
    ['/collect/demo#key=demo-only', 'upload-request', 'Public upload request'],
    ['/album/color-and-form', 'album', 'Public album'],
    [`/view/${images[0].id}`, 'public-viewer', 'Public image viewer'],
    ['/api-docs', 'api-explorer', 'API explorer'],
    ['/account/reset', 'password-reset', 'Password reset'],
    ['/account/register', 'register', 'Account registration'],
    ['/account/verify', 'email-verification', 'Email verification']
  ]) {
    await page.goto(path);
    await shot(file, title);
  }
  const statusSource = readFileSync('src/lib/status.ts', 'utf8');
  for (const match of statusSource.matchAll(/^  '(\d+)':/gm)) {
    await page.goto(`/status/${match[1]}`);
    await shot(`status-${match[1]}`, `Status ${match[1]}`);
  }
  mode = 'login';
  await page.goto('/');
  await shot('sign-in', 'Sign in');
  mode = 'setup';
  await page.goto('/');
  await shot('setup', 'First-run setup');
  await page
    .getByLabel('Setup key', { exact: true })
    .fill('documentation-demo-key-not-a-real-secret');
  await page.getByRole('button', { name: 'Start setting up', exact: true }).click();
  for (let i = 0; i < 10; i++) {
    await expect(page.getByLabel(`Step ${i + 1} of 10`, { exact: true })).toBeVisible();
    if (i === 1) {
      await page.getByLabel('Your name', { exact: true }).fill('Alex Demo');
      await page.getByLabel('Email address', { exact: true }).fill('alex@example.test');
      await page.getByLabel('Password', { exact: true }).fill('Documentation-demo-only-2026');
      await page
        .getByLabel('Confirm password', { exact: true })
        .fill('Documentation-demo-only-2026');
    }
    await shot(`setup-${String(i + 1).padStart(2, '0')}`, `Setup step ${i + 1}`);
    if (i < 9) await page.getByRole('button', { name: 'Continue', exact: true }).click();
  }
  writeFileSync(
    `${output}/manifest.json`,
    JSON.stringify(
      {
        generated: '2026-11-27',
        source: 'Real Svelte UI with synthetic API fixtures; not live backend verification.',
        viewport: { desktop: '1440×960', mobile: '390×844' },
        captures
      },
      null,
      2
    ) + '\n'
  );
  expect([...unknown], 'Every captured API response must have an explicit fixture').toEqual([]);
  const intro =
    '# A look inside Luma\n\nThese are screenshots of the **real Svelte application**, rendered with fictional accounts, original geometric artwork and synthetic API responses. They contain no private media or live credentials. They illustrate the interface; they do not verify backend integrations or deployment. Fresh installations start empty.\n\nDesktop: **1440 × 960**. Mobile: **390 × 844**. Capture date: **27 November 2026**.\n\n## Regenerate the tour\n\nFrom the repository root:\n\n```sh\nnpm ci --prefix web\ncd web\nnpx playwright install chromium\nnpm run screenshots\n```\n\nThe command starts isolated local services on ports **5175** and **18081**, captures the pages, renders the PNG logo, checks browser errors and horizontal overflow, and rewrites this gallery and its [manifest](screenshots/manifest.json). No database is required. Set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` if using a separately installed compatible Chromium. Fixtures live in `web/tests/preview-data.mjs`; interactions live in `web/tests/documentation.capture.ts`. Do not point this harness at a live instance.\n\nWorkspace sections have URLs under `/workspace/`, while `/` opens the unfiled library. Preview filenames are not application URLs. Administration screenshots include sections of the same long page. Optional community features are shown enabled in the fixtures. Status previews intentionally return their corresponding HTTP status codes.\n\n';
  const groups = [
    ['Workspace and organization', /^(library|dashboard|favorites|folders|collections|bulk|trash)/],
    [
      'Editing, uploads and sharing',
      /^(image-|compressor|viewer|layer-|versions|protected-|uploads|shared-|sharex-)/
    ],
    [
      'Analytics, integrations and administration',
      /^(analytics|integrations|administration|admin-|branding|domains|policy|roles)/
    ],
    ['Settings, themes and mobile', /^(settings|theme-|account|storage|notifications|mobile-)/],
    [
      'Public pages and authentication',
      /^(explore|guest-|upload-request|album|public-|api-|password-|register|email-|sign-in)/
    ],
    ['First-run setup', /^setup/],
    ['Status pages', /^status-/]
  ] as const;
  let gallery = intro;
  for (const [title, pattern] of groups) {
    const rows = captures.filter((c) => pattern.test(c.file));
    gallery += `## ${title}\n\n`;
    for (let i = 0; i < rows.length; i += 2) {
      const a = rows[i],
        b = rows[i + 1];
      gallery += `| ${a.title} | ${b?.title ?? ''} |\n| --- | --- |\n| [![${a.title}](screenshots/${a.file})](screenshots/${a.file}) | ${b ? `[![${b.title}](screenshots/${b.file})](screenshots/${b.file})` : ''} |\n\n`;
    }
  }
  gallery +=
    '## Features beyond a screenshot\n\nStorage migration, encrypted backups, restore, garbage collection, scanner behavior, resumable transport, authorization, webhook signing and external-client delivery are operational behavior. See [storage](STORAGE.md), [uploads](UPLOADS.md), [processing](PROCESSING.md), [integrations](INTEGRATIONS.md) and [testing](TESTING.md) for their workflows and validation boundaries. A screenshot cannot establish these properties.\n';
  writeFileSync('../docs/SCREENSHOTS.md', gallery);
});
