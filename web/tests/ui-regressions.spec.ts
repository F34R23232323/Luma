import { test, expect, type Page } from '@playwright/test';

// Isolate UI regressions from the database: real Svelte pages, deterministic API responses.
const image = {
  id: '1234567890abcdef12345678',
  custom_slug: null,
  title: 'Blue artwork',
  filename: 'art.png',
  description: '',
  extension: 'png',
  mime: 'image/png',
  size: 1024,
  width: 1200,
  height: 800,
  folder_id: null,
  visibility: 'unlisted',
  favorite: false,
  tags: [],
  source: 'Web',
  frames: 1,
  sha256: 'test',
  original_filename: 'art.png',
  rating: 0,
  pinned: false,
  palette: [],
  metadata: {},
  views: 0,
  downloads: 0,
  created_at: '2026-11-27T10:00:00Z',
  updated_at: '2026-11-27T10:00:00Z',
  deleted_at: null,
  expires_at: null
};
const metrics = {
  requests: 18,
  viewer_visits: 1,
  unique_viewer_days: 1,
  downloads: 0,
  bandwidth: 3400000,
  automated_requests: 3,
  thumbnails: 5,
  conditional_requests: 0,
  cache_hits: 2,
  cache_misses: 1,
  transforms: 1,
  average_ms: 4
};
const inventory = {
  images: 37,
  trash: 1,
  storage: 4900000,
  quota: 10000000000,
  today: 38,
  week: 38,
  month: 38,
  folders: 1,
  collections: 0,
  all_time_requests: 17,
  all_time_downloads: 0
};

async function mockApp(
  page: Page,
  initial: Partial<Omit<typeof image, 'custom_slug'>> & { custom_slug?: string | null } = {}
) {
  let currentImage = { ...image, ...initial };
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.route('**/api/v1/**', async (route) => {
    const url = new URL(route.request().url());
    const endpoint = url.pathname.replace('/api/v1', '');
    let data: unknown = [];
    if (endpoint === '/branding') return route.fulfill({ status: 503, json: {} });
    if (endpoint === '/auth/status')
      data = {
        initialized: true,
        name: 'Luma',
        accent: '#b7a1ff',
        max_upload_size: 20971520,
        announcements: []
      };
    else if (endpoint === '/auth/me')
      data = {
        id: 'owner',
        name: 'Test account',
        email: 'test@example.test',
        role: 'admin',
        quota: inventory.quota,
        settings: {},
        permissions: ['*']
      };
    else if (endpoint === '/folders')
      data = [
        {
          id: 'folder',
          name: 'A folder with a long descriptive name',
          parent_id: null,
          count: 1,
          size: 1024,
          color: '#b7a1ff'
        }
      ];
    else if (endpoint === '/stats')
      data = {
        summary: { ...inventory, favorites: 0, requests: 18, downloads: 0 },
        quota: inventory.quota,
        bandwidth: 0,
        history: [],
        formats: [],
        sources: [],
        activity: []
      };
    else if (endpoint === '/images') data = { images: [currentImage], total: 1 };
    else if (endpoint === `/images/${image.id}`) {
      if (route.request().method() === 'PATCH')
        currentImage = { ...currentImage, ...route.request().postDataJSON() };
      data = currentImage;
    } else if (endpoint === '/notifications') data = { notifications: [], unread: 0 };
    else if (endpoint === '/admin') data = { users: [] };
    else if (endpoint.endsWith('/comments')) data = { available: false, comments: [] };
    else if (endpoint === '/profiles')
      data = [
        {
          id: 'profile',
          name: 'Desktop captures',
          folder_id: null,
          collection_id: null,
          visibility: 'unlisted',
          tags: [],
          date_routing: 'none',
          expires_hours: null,
          max_size: 20971520,
          revoked_at: null,
          last_used_at: null,
          upload_count: 3,
          created_at: image.created_at,
          options: {
            rules: [
              { kind: 'filename', pattern: '*.png', key: '', folder_id: 'folder', subpath: '' }
            ]
          }
        }
      ];
    else if (endpoint === '/analytics')
      data = {
        current: metrics,
        previous: Object.fromEntries(Object.keys(metrics).map((key) => [key, 0])),
        inventory,
        history: [{ ...metrics, at: image.created_at }],
        uploads: [],
        storage_history: [],
        downloads: [],
        most_viewed: [],
        formats: [],
        folder_storage: [],
        sources: [],
        recent: [],
        popular: [],
        shares: [],
        active_folders: [],
        activity: [],
        distributions: {},
        collection: {
          enabled: true,
          geography: false,
          country_database: false,
          retention_days: 90
        },
        first_recorded_at: image.created_at,
        period: {
          start: '2026-10-28T00:00:00Z',
          end: '2026-11-27T00:00:00Z',
          days: 30,
          bucket: 'day'
        },
        scope: {},
        can_global: true
      };
    await route.fulfill({ json: data });
  });
  await page.route(/\/(i|t)\//, (route) =>
    route.fulfill({ path: 'tests/fixtures/viewer.png', contentType: 'image/png' })
  );
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Open Blue artwork', exact: true })).toBeVisible();
  return errors;
}

async function navigate(page: Page, name: string) {
  const open = page.getByRole('button', { name: 'Open navigation', exact: true });
  if (await open.isVisible()) await open.click();
  await page
    .getByRole('complementary')
    .getByRole('button', { name: new RegExp(`^${name}( \\d+)?$`) })
    .click();
}

test('workspace motion supports full, subtle, off and system reduced motion', async ({ page }) => {
  const errors = await mockApp(page);
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  const card = page.locator('.media-card').first();
  await expect(card).toHaveCSS('animation-name', 'luma-arrive');
  const restingFrame = await page.locator('.art-frame-front').evaluate((el) => getComputedStyle(el).transform);
  await page.locator('.quick-upload').hover();
  await expect.poll(() => page.locator('.art-frame-front').evaluate((el) => getComputedStyle(el).transform)).not.toBe(restingFrame);

  for (const mode of ['subtle', 'off', 'full']) {
    await page.evaluate((value) => { document.documentElement.dataset.motion = value; }, mode);
    if (mode === 'full') await page.emulateMedia({ reducedMotion: 'reduce' });
    await expect(card).toHaveCSS('animation-name', mode === 'subtle' ? 'luma-fade' : 'none');
    await expect(card).toHaveCSS('animation-delay', '0s');
    await page.getByRole('button', { name: 'New folder', exact: true }).click();
    const modal = page.getByRole('dialog');
    await expect(modal).toBeVisible();
    await expect.poll(() => modal.evaluate((el) => el.getAnimations().filter((a) => a.playState === 'running').length)).toBe(0);
    await expect(modal).toHaveCSS('transform', 'none');
    await page.keyboard.press('Escape');
    await expect(modal).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'New folder', exact: true })).toBeFocused();
  }
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.getByRole('button', { name: 'New folder', exact: true }).click();
  const modal = page.getByRole('dialog');
  await expect(modal).toBeVisible();
  // Finish the transition and verify it does not leave a transformed fixed container.
  await expect.poll(() => modal.evaluate((el) => el.getAnimations().filter((a) => a.playState === 'running').length)).toBe(0);
  await expect(modal).toHaveCSS('transform', 'none');
  await page.keyboard.press('Escape');
  await expect(modal).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('workspace sections have direct URLs and follow browser history', async ({ page }) => {
  const errors = await mockApp(page);
  await navigate(page, 'Dashboard');
  await expect(page).toHaveURL(/\/workspace\/dashboard$/);
  await expect(page).toHaveTitle('Dashboard · Luma');
  await navigate(page, 'Favorites');
  await expect(page).toHaveURL(/\/workspace\/favorites$/);
  await page.goBack();
  await expect(page).toHaveURL(/\/workspace\/dashboard$/);
  await expect(page.locator('.breadcrumb strong')).toHaveText('Dashboard');
  await page.goto('/workspace/compressor');
  await expect(page.locator('.breadcrumb strong')).toHaveText('Compressor');
  await expect(page).toHaveTitle('Compressor · Luma');
  await page.goto('/workspace/library?folder=folder');
  await expect(page.locator('.breadcrumb strong')).toHaveText('A folder with a long descriptive name');
  await page.goto('/workspace/unknown');
  await expect(page.getByText('This workspace page does not exist.')).toBeVisible();
  expect(errors).toEqual([]);
});

test('GIF library filter and ShareX recording presets are usable on desktop and mobile', async ({ page }) => {
  const errors = await mockApp(page);
  const request = page.waitForRequest((r) => r.url().includes('/api/v1/images?') && new URL(r.url()).searchParams.get('format') === 'gif');
  await page.getByRole('button', { name: 'GIFs', exact: true }).click();
  await request;
  await expect(page.getByRole('button', { name: 'GIFs', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('region', { name: 'Videos and files' })).toHaveCount(0);
  await navigate(page, 'ShareX integration');
  await page.getByRole('button', { name: 'Recordings & speed', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Fast GIF', exact: true })).toBeVisible();
  await page.screenshot({ path: '../docs/screenshots/sharex-recordings.png', fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect.poll(() => page.locator('.sidebar').evaluate((el) => el.getBoundingClientRect().right)).toBeLessThanOrEqual(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({ path: '../docs/screenshots/sharex-recordings-mobile.png', fullPage: true });
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.getByRole('button', { name: /^Upload profiles/ }).click();
  const saved: any[] = [];
  await page.route('**/api/v1/profiles/profile', async (route) => { saved.push(route.request().postDataJSON()); await route.fulfill({ json: { success: true } }); });
  await page.getByRole('button', { name: 'Configure', exact: true }).click();
  await page.getByText('Processing & links', { exact: true }).click();
  await page.getByRole('combobox', { name: /Recording conversion/ }).click();
  await page.getByRole('option', { name: 'Balanced GIF · 640px / 15 FPS', exact: true }).click();
  await page.getByRole('button', { name: 'Save profile', exact: true }).click();
  await expect.poll(() => saved.length).toBe(1);
  expect(saved[0].options.video_gif).toBe('balanced');
  expect(errors).toEqual([]);
});

test('gallery navigation hides old images throughout loading and ignores late responses', async ({
  page
}) => {
  const errors = await mockApp(page);
  await page.waitForLoadState('networkidle');
  let releaseFavorites!: () => void;
  const favoritesGate = new Promise<void>((resolve) => (releaseFavorites = resolve));
  let releaseFolder!: () => void;
  const folderGate = new Promise<void>((resolve) => (releaseFolder = resolve));
  let favoritesRequested = false;
  let folderRequested = false;
  await page.route('**/api/v1/images?*', async (route) => {
    const query = new URL(route.request().url()).searchParams;
    if (query.has('favorite')) {
      favoritesRequested = true;
      await favoritesGate;
      return route.fulfill({ json: { images: [{ ...image, title: 'Late favorite' }], total: 1 } });
    }
    if (query.has('folder')) {
      folderRequested = true;
      await folderGate;
      return route.fulfill({ json: { images: [], total: 0 } });
    }
    return route.fulfill({ json: { images: [image], total: 1 } });
  });
  await navigate(page, 'Favorites');
  await expect(page.locator('.media-card')).toHaveCount(0);
  await expect(page.locator('.skeleton-grid')).toBeVisible();
  await expect.poll(() => favoritesRequested).toBe(true);
  await page
    .getByRole('navigation', { name: 'Folders', exact: true })
    .getByRole('button')
    .first()
    .click();
  await expect.poll(() => folderRequested).toBe(true);
  const lateResponse = page.waitForResponse((r) => r.url().includes('favorite=true'));
  releaseFavorites();
  await lateResponse;
  await expect(page.locator('.media-card')).toHaveCount(0);
  await expect(page.locator('.skeleton-grid')).toBeVisible();
  releaseFolder();
  await expect(page.locator('.library-empty')).toBeVisible();
  await expect(page.locator('.media-card')).toHaveCount(0);
  await navigate(page, 'Media library');
  await expect(page.getByRole('button', { name: 'Open Blue artwork', exact: true })).toBeVisible();
  expect(errors).toEqual([]);
});

test('unfiled library excludes folder captures while favorites and collections span folders', async ({
  page
}) => {
  const errors = await mockApp(page);
  await page.waitForLoadState('networkidle');
  const capture = {
    ...image,
    id: 'abcdef123456789012345678',
    title: 'ShareX capture',
    source: 'ShareX',
    folder_id: 'folder',
    favorite: true
  };
  const queries: URLSearchParams[] = [];
  await page.route('**/api/v1/images?*', (route) => {
    const query = new URL(route.request().url()).searchParams;
    queries.push(query);
    const list = query.get('unfiled') === 'true' ? [image] : [capture];
    return route.fulfill({ json: { images: list, total: list.length } });
  });
  await page.route('**/api/v1/collections', (route) =>
    route.fulfill({
      json: [{ id: 'collection', name: 'Capture collection', count: 1, size: 1024 }]
    })
  );
  await page.reload();
  await expect(page.getByRole('button', { name: 'Open Blue artwork', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Open ShareX capture', exact: true })).toHaveCount(
    0
  );
  expect(queries.at(-1)?.get('unfiled')).toBe('true');
  await page
    .getByRole('navigation', { name: 'Folders', exact: true })
    .getByRole('button')
    .first()
    .click();
  await expect(
    page.getByRole('button', { name: 'Open ShareX capture', exact: true })
  ).toBeVisible();
  expect(queries.at(-1)?.get('folder')).toBe('folder');
  expect(queries.at(-1)?.has('unfiled')).toBe(false);
  await navigate(page, 'Favorites');
  await expect.poll(() => queries.at(-1)?.get('favorite')).toBe('true');
  await expect(
    page.getByRole('button', { name: 'Open ShareX capture', exact: true })
  ).toBeVisible();
  expect(queries.at(-1)?.has('unfiled')).toBe(false);
  await navigate(page, 'Trash');
  await expect.poll(() => queries.at(-1)?.get('trash')).toBe('true');
  expect(queries.at(-1)?.has('unfiled')).toBe(false);
  await navigate(page, 'Collections');
  await page
    .getByRole('button', { name: /Capture collection/ })
    .first()
    .click();
  await expect.poll(() => queries.at(-1)?.get('collection')).toBe('collection');
  await expect(
    page.getByRole('button', { name: 'Open ShareX capture', exact: true })
  ).toBeVisible();
  expect(queries.at(-1)?.has('unfiled')).toBe(false);
  expect(errors).toEqual([]);
});

test('failed gallery loads do not restore previous images or keep the loading skeleton', async ({
  page
}) => {
  const errors = await mockApp(page);
  await page.waitForLoadState('networkidle');
  await page.route('**/api/v1/images?*', (route) =>
    route.fulfill({ status: 503, json: { error: 'Gallery temporarily unavailable' } })
  );
  await navigate(page, 'Favorites');
  await expect(page.getByText('Gallery temporarily unavailable', { exact: true })).toBeVisible();
  await expect(page.locator('.media-card')).toHaveCount(0);
  await expect(page.locator('.skeleton-grid')).toHaveCount(0);
  expect(errors).toEqual([]);
});

async function studioImage(page: Page, stripeWidth = 4, width = 320, height = 200) {
  const png = await page.evaluate(
    ({ stripeWidth, width, height }) => {
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext('2d')!;
      for (let x = 0; x < width; x += stripeWidth) {
        ctx.fillStyle = x % (stripeWidth * 2) === 0 ? '#ffffff' : '#222222';
        ctx.fillRect(x, 0, stripeWidth, height);
      }
      return canvas.toDataURL().split(',')[1];
    },
    { stripeWidth, width, height }
  );
  await page.getByLabel('Open image file', { exact: true }).setInputFiles({
    name: 'stripes.png',
    mimeType: 'image/png',
    buffer: Buffer.from(png, 'base64')
  });
  await expect(page.getByLabel('Image editing canvas', { exact: true })).toBeVisible();
}

test('image studio intensity blends a fixed size independently and exports the same pixels', async ({
  page
}) => {
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  await studioImage(page, 32);
  const canvas = page.getByLabel('Image editing canvas', { exact: true });
  const pixels = () =>
    canvas.evaluate((el: HTMLCanvasElement) =>
      Array.from(el.getContext('2d')!.getImageData(0, 100, 320, 1).data)
    );
  // Chromium can switch canvas rasterization after repeated readback, differing
  // by a rounding level between CPU and GPU filtering.
  const expectSamePixels = (actual: number[], expected: number[]) =>
    expect(
      Math.max(...actual.map((value, i) => Math.abs(value - expected[i])))
    ).toBeLessThanOrEqual(2);
  // Compare neighbouring stripe centres; a smooth overall colour gradient is
  // expected after a wide blur and is not surviving stripe detail.
  const contrast = (data: number[]) =>
    Math.max(...[80, 112, 144, 176, 208].map((x) => Math.abs(data[x * 4] - data[(x + 32) * 4])));
  const original = await pixels();
  await page.getByRole('button', { name: 'Apply to whole image', exact: true }).click();
  for (const effect of ['Soft blur', 'Pixelate', 'Motion blur']) {
    await page.getByRole('button', { name: effect, exact: true }).click();
    const intensity = page.getByRole('slider', { name: /Intensity/ });
    await intensity.fill('25');
    const low = await pixels();
    await intensity.fill('100');
    const high = await pixels();
    // Amount must mix the same fixed-size effect, not change its radius/grid.
    expectSamePixels(
      low,
      original.map((value, i) => Math.round(value * 0.75 + high[i] * 0.25))
    );
    expect(contrast(high), effect).toBeLessThan(contrast(low) / 3);
    expect(high.filter((_, i) => i % 4 === 3).every((alpha) => alpha === 255)).toBe(true);
    if (effect === 'Soft blur') {
      // Full intensity must not retain sharp original stripes at image edges.
      expect(Math.abs(high[31 * 4] - high[32 * 4])).toBeLessThan(5);
    }
    await page.getByRole('button', { name: 'Original', exact: true }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Download image', exact: true }).click();
    const stream = await (await downloading).createReadStream();
    const chunks: Buffer[] = [];
    for await (const chunk of stream!) chunks.push(chunk);
    const exported = await page.evaluate(async (base64) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const out = document.createElement('canvas');
      out.width = image.width;
      out.height = image.height;
      const ctx = out.getContext('2d')!;
      ctx.drawImage(image, 0, 0);
      return Array.from(ctx.getImageData(0, 100, 320, 1).data);
    }, Buffer.concat(chunks).toString('base64'));
    expectSamePixels(exported, high);
    await page.getByRole('button', { name: 'Original', exact: true }).click();
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    expectSamePixels(await pixels(), low);
    await page.getByRole('button', { name: 'Redo', exact: true }).click();
    expectSamePixels(await pixels(), high);
    await page.getByRole('button', { name: 'Select region 1', exact: true }).click();
    const size = page.getByRole('slider', { name: /Blur size|Block size/ });
    await size.fill('40');
    expect(await pixels()).not.toEqual(high);
    await size.fill('160');
    await page.getByRole('button', { name: 'Select region 1', exact: true }).click();
  }
  expect(errors).toEqual([]);
});

test('maximum intensity handles a near-limit image and respects ellipse boundaries', async ({
  page
}) => {
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  await studioImage(page, 32, 4096, 3906);
  const canvas = page.getByLabel('Image editing canvas', { exact: true });
  const sample = () =>
    canvas.evaluate((el: HTMLCanvasElement) => {
      const ctx = el.getContext('2d')!;
      return {
        corner: Array.from(ctx.getImageData(0, 0, 1, 1).data),
        centre: Array.from(ctx.getImageData(2048, 1953, 1, 1).data)
      };
    });
  const original = await sample();
  await page.getByLabel('Region shape', { exact: true }).selectOption('ellipse');
  await page.getByRole('slider', { name: /Blur size/ }).fill('800');
  await page.getByRole('button', { name: 'Apply to whole image', exact: true }).click();
  for (const effect of ['Soft blur', 'Pixelate', 'Motion blur']) {
    await page.getByRole('button', { name: effect, exact: true }).click();
    const result = await sample();
    expect(result.corner).toEqual(original.corner);
    expect(result.centre).not.toEqual(original.centre);
    expect(result.centre[3]).toBe(255);
  }
  expect(errors).toEqual([]);
});

test('image studio edits pixels, preserves regions across tabs, and resumes saved projects', async ({
  page
}) => {
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  await studioImage(page);
  const canvas = page.getByLabel('Image editing canvas', { exact: true });
  const original = await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL());
  await page.getByRole('button', { name: 'Apply to whole image', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Select region 1', exact: true })).toBeVisible();
  expect(await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL())).not.toBe(original);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  expect(await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL())).toBe(original);
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  await page.getByRole('button', { name: 'Select region 1', exact: true }).click();
  await page.getByRole('button', { name: 'Solid cover', exact: true }).click();
  const pixel = () =>
    canvas.evaluate((el: HTMLCanvasElement) => [
      ...el.getContext('2d')!.getImageData(150, 100, 1, 1).data
    ]);
  expect(await pixel()).toEqual([0, 0, 0, 255]);
  await page.getByRole('button', { name: 'Original', exact: true }).click();
  expect(await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL())).toBe(original);
  // Export must ignore the temporary Original preview and contain the flattened edit.
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download image', exact: true }).click();
  const exported = await download;
  expect(exported.suggestedFilename()).toBe('stripes.png');
  const stream = await exported.createReadStream();
  const chunks: Buffer[] = [];
  for await (const chunk of stream!) chunks.push(chunk);
  expect(
    await page.evaluate(async (base64) => {
      const im = new Image();
      im.src = `data:image/png;base64,${base64}`;
      await im.decode();
      const c = document.createElement('canvas');
      c.width = im.width;
      c.height = im.height;
      c.getContext('2d')!.drawImage(im, 0, 0);
      return [...c.getContext('2d')!.getImageData(150, 100, 1, 1).data];
    }, Buffer.concat(chunks).toString('base64'))
  ).toEqual([0, 0, 0, 255]);
  await page.getByRole('button', { name: 'Original', exact: true }).click();
  await page.getByLabel('Project name', { exact: true }).fill('Private screenshot');
  await page.getByRole('button', { name: 'Save project', exact: true }).click();
  await expect(page.getByText('Saved in this browser', { exact: true })).toBeVisible();
  await navigate(page, 'Media library');
  await navigate(page, 'Image editor');
  expect(await pixel()).toEqual([0, 0, 0, 255]);
  await page.reload();
  await navigate(page, 'Image editor');
  await page.getByRole('button', { name: 'Resume', exact: true }).click();
  await expect(page.getByLabel('Project name', { exact: true })).toHaveValue('Private screenshot');
  expect(await pixel()).toEqual([0, 0, 0, 255]);
  expect(errors).toEqual([]);
});

test('image studio draws and moves blocks, supports all effects, and uploads flattened copies with explicit visibility', async ({
  page
}) => {
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  await studioImage(page);
  const canvas = page.getByLabel('Image editing canvas', { exact: true });
  const box = (await canvas.boundingBox())!;
  await page.getByLabel('Canvas zoom', { exact: true }).selectOption('50');
  expect(Math.round((await canvas.boundingBox())!.width)).toBe(160);
  await page.getByLabel('Canvas zoom', { exact: true }).selectOption('0');
  await page.mouse.move(box.x + 20, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 120, box.y + 90, { steps: 4 });
  await page.mouse.up();
  await expect(page.getByRole('button', { name: 'Select region 1', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Select / move', exact: true }).click();
  const left = Number(await page.getByLabel('Left', { exact: true }).inputValue());
  await page.mouse.move(box.x + 50, box.y + 45);
  await page.mouse.down();
  await page.mouse.move(box.x + 70, box.y + 55);
  await page.mouse.up();
  expect(Number(await page.getByLabel('Left', { exact: true }).inputValue())).toBeGreaterThan(left);
  const effects = [];
  for (const effect of ['Soft blur', 'Pixelate', 'Motion blur', 'Solid cover']) {
    await page.getByRole('button', { name: effect, exact: true }).click();
    effects.push(await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL()));
  }
  expect(new Set(effects).size).toBe(4);
  await page.getByLabel('Region shape', { exact: true }).selectOption('ellipse');
  await page.getByLabel('Width', { exact: true }).fill('75');
  await page.getByLabel('Width', { exact: true }).press('Tab');
  const uploads: {
    options: { visibility: string; duplicates: string; retain_metadata: boolean };
    size: number;
  }[] = [];
  const bodies: Buffer[] = [];
  await page.route('**/api/v1/uploads**', async (route) => {
    const req = route.request();
    if (req.url().endsWith('/uploads') && req.method() === 'POST') {
      uploads.push(req.postDataJSON());
      await route.fulfill({ json: { id: 'studio-upload' } });
    } else if (req.method() === 'PATCH') {
      bodies.push(req.postDataBuffer()!);
      await route.fulfill({ json: { offset: bodies.at(-1)!.length } });
    } else if (req.url().endsWith('/complete'))
      await route.fulfill({ json: { id: 'edited', url: 'http://localhost/i/edited.png' } });
    else await route.fulfill({ json: {} });
  });
  await page.getByRole('button', { name: 'Upload to library', exact: true }).click();
  await expect(page.getByLabel('Private image URL', { exact: true })).toHaveValue(
    'http://localhost/i/edited.png'
  );
  await page.getByRole('button', { name: 'Create image URL', exact: true }).click();
  await expect(page.getByLabel('Shareable image URL', { exact: true })).toHaveValue(
    'http://localhost/i/edited.png'
  );
  expect(uploads.map((u) => u.options.visibility)).toEqual(['private', 'unlisted']);
  expect(
    uploads.every((u) => u.options.duplicates === 'keep' && u.options.retain_metadata === false)
  ).toBe(true);
  expect(bodies[0].subarray(0, 8).toString('hex')).toBe('89504e470d0a1a0a');
  expect(bodies[0].length).toBe(uploads[0].size);
  await page.screenshot({ path: 'test-results/image-studio-desktop.png', fullPage: true });
  expect(errors).toEqual([]);
});

test('image studio exports JPEG and WebP and reports failed uploads without a link', async ({
  page
}) => {
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  await studioImage(page);
  for (const format of ['jpg', 'webp']) {
    await page.getByLabel('Export format', { exact: true }).selectOption(format);
    const download = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Download image', exact: true }).click();
    const result = await download;
    expect(result.suggestedFilename()).toBe(`stripes.${format}`);
    const stream = await result.createReadStream(),
      chunks: Buffer[] = [];
    for await (const chunk of stream!) chunks.push(chunk);
    const body = Buffer.concat(chunks);
    if (format === 'jpg') expect(body.subarray(0, 3).toString('hex')).toBe('ffd8ff');
    else expect(body.subarray(8, 12).toString()).toBe('WEBP');
  }
  let cancelled = false;
  await page.route('**/api/v1/uploads**', async (route) => {
    const method = route.request().method();
    if (method === 'POST') await route.fulfill({ json: { id: 'failed-upload' } });
    else if (method === 'PATCH')
      await route.fulfill({ status: 413, json: { error: 'Storage quota exceeded.' } });
    else {
      cancelled = true;
      await route.fulfill({ json: {} });
    }
  });
  await page.getByRole('button', { name: 'Create image URL', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('Storage quota exceeded.');
  expect(cancelled).toBe(true);
  await expect(page.getByLabel('Shareable image URL', { exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Create image URL', exact: true })).toBeEnabled();
  expect(errors).toEqual([]);
});

test('image studio project backup round trips and invalid imports preserve the current image', async ({
  page
}) => {
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  await studioImage(page);
  await page.getByRole('button', { name: 'Pixelate', exact: true }).click();
  await page.getByRole('button', { name: 'Apply to whole image', exact: true }).click();
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Project backup', exact: true }).click();
  const file = await download,
    stream = await file.createReadStream(),
    chunks: Buffer[] = [];
  for await (const chunk of stream!) chunks.push(chunk);
  const backup = Buffer.concat(chunks);
  const project = JSON.parse(backup.toString());
  expect(project.source).toMatch(/^data:image\/png;base64,/);
  expect(project.regions[0].kind).toBe('pixelate');
  expect(project.regions[0].intensityMode).toBe('blend');
  const canvas = page.getByLabel('Image editing canvas', { exact: true });
  const edited = await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL());
  await page.getByRole('button', { name: 'Save project', exact: true }).click();
  await expect(page.getByText('Saved in this browser', { exact: true })).toBeVisible();
  await page.reload();
  await navigate(page, 'Image editor');
  await page
    .getByLabel('Open project file', { exact: true })
    .setInputFiles({ name: 'stripes.luma.json', mimeType: 'application/json', buffer: backup });
  await expect(page.getByRole('button', { name: 'Select region 1', exact: true })).toBeVisible();
  expect(await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL())).toBe(edited);
  await page.getByLabel('Open project file', { exact: true }).setInputFiles({
    name: 'invalid.json',
    mimeType: 'application/json',
    buffer: Buffer.from('{"version":8}')
  });
  await expect(page.getByRole('alert')).toContainText('not a supported Luma project');
  await expect(page.getByRole('button', { name: 'Select region 1', exact: true })).toBeVisible();
  // Both historical renderers survive import and geometry-only edits.
  page.on('dialog', (dialog) => dialog.accept());
  for (const mode of [undefined, 'strength']) {
    project.regions[0].intensityMode = mode;
    project.regions[0].size = 20;
    await page.getByLabel('Open project file', { exact: true }).setInputFiles({
      name: 'legacy.luma.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(project))
    });
    await page.getByRole('button', { name: 'Select region 1', exact: true }).click();
    await expect(page.getByText(/This saved region uses the older effect/)).toBeVisible();
    const legacy = await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL());
    await page.getByLabel('Width', { exact: true }).fill('319');
    await page.getByLabel('Width', { exact: true }).press('Tab');
    await expect(page.getByText(/This saved region uses the older effect/)).toBeVisible();
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    expect(await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL())).toBe(legacy);
    await page.getByRole('button', { name: 'Select region 1', exact: true }).click();
    await page.getByRole('slider', { name: /Intensity/ }).fill('99');
    await expect(page.getByText(/This saved region uses the older effect/)).toHaveCount(0);
    expect(await canvas.evaluate((el: HTMLCanvasElement) => el.toDataURL())).not.toBe(legacy);
  }
  expect(errors).toEqual([]);
});

test('image studio fits a phone and provides precise region controls', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  await studioImage(page);
  await page.getByRole('button', { name: 'Apply to whole image', exact: true }).click();
  await page.getByLabel('Width', { exact: true }).fill('80');
  await page.getByLabel('Width', { exact: true }).press('Tab');
  await expect(page.getByLabel('Width', { exact: true })).toHaveValue('80');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({ path: 'test-results/image-studio-mobile.png', fullPage: true });
  expect(errors).toEqual([]);
});

for (const changedAfterLoad of [false, true]) {
  test(`dashboard copies the exact imported GIF slug (database changed after load: ${changedAfterLoad})`, async ({
    page
  }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'clipboard', {
        value: {
          writeText: async (text: string) => {
            (window as unknown as { copiedLink: string }).copiedLink = text;
          },
          write: async (items: ClipboardItem[]) => {
            (window as unknown as { copiedLink: string }).copiedLink = await (
              await items[0].getType('text/plain')
            ).text();
          }
        }
      });
    });
    const imported = {
      extension: 'gif',
      mime: 'image/gif',
      frames: 2,
      custom_slug: 'uBCbEUJVe9yW'
    };
    const errors = await mockApp(page, {
      ...imported,
      custom_slug: changedAfterLoad ? null : imported.custom_slug
    });
    if (changedAfterLoad) {
      await page.route(`**/api/v1/images/${image.id}`, (route) =>
        route.fulfill({ json: { ...image, ...imported } })
      );
    }
    const copied = () =>
      page.evaluate(() => (window as unknown as { copiedLink: string }).copiedLink);
    await page.getByRole('button', { name: 'Open Blue artwork', exact: true }).hover();
    await page.getByRole('button', { name: 'Copy link to Blue artwork', exact: true }).click();
    await expect.poll(copied).toMatch(/\/i\/uBCbEUJVe9yW\.gif$/);
    await page.getByRole('button', { name: 'More actions for Blue artwork', exact: true }).click();
    await page.getByRole('button', { name: 'Copy direct link', exact: true }).click();
    await expect.poll(copied).toMatch(/\/i\/uBCbEUJVe9yW\.gif$/);
    await page.getByRole('button', { name: 'Open Blue artwork', exact: true }).click();
    await page.getByRole('button', { name: 'Share', exact: true }).click();
    await expect(page.getByRole('textbox', { name: 'Image URL', exact: true })).toHaveValue(
      /\/i\/uBCbEUJVe9yW\.gif$/
    );
    await page.getByRole('button', { name: 'Copy direct link', exact: true }).click();
    await expect.poll(copied).toMatch(/\/i\/uBCbEUJVe9yW\.gif$/);
    // Clearing a slug externally must restore the ID instead of copying a retired alias.
    await page.route(`**/api/v1/images/${image.id}`, (route) =>
      route.fulfill({ json: { ...image, ...imported, custom_slug: null } })
    );
    await page.getByRole('button', { name: 'Copy direct link', exact: true }).click();
    await expect.poll(copied).toMatch(new RegExp(`/i/${image.id}\\.gif$`));
    expect(errors).toEqual([]);
  });
}

for (const width of [1440, 390]) {
  test(`custom dropdowns and ShareX configuration at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    const errors = await mockApp(page);
    await navigate(page, 'ShareX integration');
    await page.getByRole('button', { name: 'Configure', exact: true }).click();
    const modal = page.getByRole('dialog');
    await expect(modal).toBeVisible();
    const visibility = modal.getByRole('combobox', { name: 'Visibility', exact: true });
    await visibility.click();
    await expect(page.getByRole('listbox', { name: 'Visibility', exact: true })).toBeVisible();
    await page.getByRole('option', { name: 'Private · sign-in required', exact: true }).tap();
    await expect(visibility).toHaveText('Private · sign-in required');
    await visibility.press('ArrowDown');
    await visibility.press('Home');
    await visibility.press('Enter');
    await expect(visibility).toHaveText('Unlisted · anyone with link');
    await visibility.click();
    const bounds = await page
      .getByRole('listbox', { name: 'Visibility', exact: true })
      .boundingBox();
    expect(bounds!.x).toBeGreaterThanOrEqual(0);
    expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(width);
    expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(900);
    await visibility.press('Escape');
    await expect(modal).toBeVisible();
    await expect(page.locator('select:visible')).toHaveCount(0);
    await modal.getByText('Processing & links', { exact: true }).click();
    await expect(modal.getByRole('combobox', { name: 'Output format', exact: true })).toBeVisible();
    await modal
      .getByRole('combobox', { name: 'Output format', exact: true })
      .scrollIntoViewIfNeeded();
    await modal.screenshot({ path: `test-results/upload-profile-processing-${width}.png` });
    await modal.getByText('Automatic routing', { exact: true }).click();
    await modal.getByLabel('Uploader metadata', { exact: true }).scrollIntoViewIfNeeded();
    await expect(modal.getByRole('button', { name: 'Save profile', exact: true })).toBeInViewport();
    await expect(modal.getByRole('button', { name: 'Close dialog', exact: true })).toBeInViewport();
    expect(await modal.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await modal.screenshot({ path: `test-results/upload-profile-routing-${width}.png` });
    expect(errors).toEqual([]);
  });

  test(`analytics and image inspector fit at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    const errors = await mockApp(page);
    await navigate(page, 'Analytics');
    await expect(page.getByRole('heading', { name: 'Library now', exact: true })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Traffic', exact: true })).toBeVisible();
    const period = page.getByRole('combobox', { name: 'Analytics date range' });
    await period.click();
    await page.getByRole('option', { name: 'Last 24 hours' }).click();
    await expect(period).toHaveText('Last 24 hours');
    await expect(page.getByRole('combobox', { name: 'Analytics interval' })).toHaveText('Hourly');
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true
    );
    await page.screenshot({ path: `test-results/analytics-${width}.png`, fullPage: true });
    await navigate(page, 'Media library');
    await page.getByRole('button', { name: 'Open Blue artwork', exact: true }).click();
    await page.getByRole('button', { name: 'Details', exact: true }).click();
    const rating = page.locator('.image-rating');
    const pin = rating.getByRole('button', { name: 'Pin image' });
    await pin.scrollIntoViewIfNeeded();
    const starBox = await rating.getByRole('button', { name: 'Rate 5 stars' }).boundingBox();
    const pinBox = await pin.boundingBox();
    expect(pinBox!.y).toBeGreaterThanOrEqual(starBox!.y + starBox!.height);
    await page.getByRole('button', { name: 'Share', exact: true }).click();
    await page.getByLabel('URL slug', { exact: true }).fill('blue-art');
    const saved = page.waitForRequest(
      (req) => req.method() === 'PATCH' && req.url().endsWith(`/images/${image.id}`)
    );
    await page.getByRole('button', { name: 'Save image URL', exact: true }).click();
    expect((await saved).postDataJSON()).toEqual({ custom_slug: 'blue-art' });
    await expect(page.getByRole('textbox', { name: 'Image URL', exact: true })).toHaveValue(
      /\/i\/blue-art\.png/
    );
    expect(errors).toEqual([]);
  });
}

const uploadDefaults = {
  folder: 'folder',
  collection: null,
  visibility: 'private',
  tags: [],
  filename_pattern: '{name}',
  format: 'original',
  quality: 90,
  expires_hours: null,
  duplicates: 'keep',
  relative_path: 'Screenshots',
  retain_metadata: false,
  use_folder_defaults: true
};

async function mockUploads(page: Page) {
  await page.route('**/api/v1/uploads/defaults', (route) =>
    route.fulfill({ json: uploadDefaults })
  );
  await page.route('**/api/v1/uploads', (route) => route.fulfill({ json: [] }));
}

for (const entry of ['picker', 'drop'] as const) {
  test(`MP4 ${entry} uploads use the private files endpoint`, async ({ page }) => {
    const errors = await mockApp(page);
    await mockUploads(page);
    const posted: string[] = [];
    const savedFile = { id: '11111111-1111-4111-8111-111111111111', filename: 'clip.MP4', kind: 'video', mime: 'video/mp4', size: 12, created_at: '2026-12-05T12:00:00Z', shared: false };
    await page.route('**/api/v1/files?*', (route) => route.fulfill({ json: { files: posted.length ? [savedFile] : [], more: false } }));
    await page.route(`**/api/v1/files/${savedFile.id}`, (route) => route.fulfill({ json: savedFile }));
    await page.route('**/api/v1/files', async (route) => {
      expect(route.request().method()).toBe('POST');
      const body = route.request().postDataBuffer()!;
      expect(body.toString()).toContain('clip.MP4');
      expect(body.toString()).toContain('ftypmp42');
      expect(body.toString()).not.toContain('name="options"');
      posted.push(route.request().url());
      await route.fulfill({ json: { id: '11111111-1111-4111-8111-111111111111' } });
    });
    await page.route('**/api/v1/uploads', async (route) => {
      expect(route.request().method()).toBe('GET');
      await route.fulfill({ json: [] });
    });
    await navigate(page, entry === 'picker' ? 'Files & Code' : 'Dashboard');
    if (entry === 'picker') {
      await page.keyboard.press('u');
      const input = page.getByLabel('Choose images, videos, audio, PDFs or ZIP archives');
      await expect(input).toHaveAttribute('accept', /\.mp4/);
      await input.setInputFiles({ name: 'clip.MP4', mimeType: 'video/mp4', buffer: Buffer.from('\0\0\0\x18ftypmp42') });
    } else {
      await page.evaluate(() => {
        const transfer = new DataTransfer();
        transfer.items.add(new File(['\0\0\0\x18ftypmp42'], 'clip.MP4', { type: '' }));
        window.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: transfer }));
      });
    }
    const dialog = page.getByRole('dialog', { name: 'Add to your library' });
    await expect(dialog.getByText('clip.MP4', { exact: true })).toBeVisible();
    await expect(dialog.getByText(/Videos, audio and PDFs appear in your media library/)).toBeVisible();
    await dialog.getByRole('button', { name: 'Upload files', exact: true }).click();
    await expect(dialog.getByText('1 of 1 uploaded')).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Open media' })).toBeVisible();
    await expect(dialog.getByLabel('Copy uploaded image URL')).toHaveCount(0);
    expect(posted).toHaveLength(1);
    if (entry === 'picker') {
      await page.setViewportSize({ width: 1440, height: 1600 });
      await dialog.screenshot({ path: '../docs/screenshots/media-upload.png' });
    }
    await dialog.getByRole('button', { name: entry === 'picker' ? 'Done' : 'Open media', exact: true }).click();
    await expect(page).toHaveURL(new RegExp(`/\\?file=${savedFile.id}`));
    await expect(page.getByRole('heading', { name: 'clip.MP4', exact: true })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Download clip.MP4' })).toBeVisible();
    await page.getByRole('dialog', { name: 'clip.MP4' }).getByRole('button', { name: 'Close dialog', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Open media clip.MP4' })).toBeVisible();
    expect(errors).toEqual([]);
  });
}

test('dashboard uploads ignore saved destinations and explicit folder uploads keep theirs', async ({
  page
}) => {
  const errors = await mockApp(page);
  await mockUploads(page);
  await navigate(page, 'Dashboard');
  await page.keyboard.press('u');
  const dialog = page.getByRole('dialog', { name: 'Add to your library' });
  await expect(dialog.getByRole('combobox', { name: 'Destination folder' })).toHaveText(
    'No folder · library root'
  );
  await dialog.getByText('Import from a URL', { exact: false }).click();
  await dialog
    .getByRole('textbox', { name: 'Remote image URL' })
    .fill('https://example.test/image.png');
  await page.route('**/api/v1/uploads/remote', (route) =>
    route.fulfill({ json: { url: '/i/test.png' } })
  );
  const request = page.waitForRequest('**/api/v1/uploads/remote');
  await dialog.getByRole('button', { name: 'Import image', exact: true }).click();
  expect((await request).postDataJSON().options).toMatchObject({ folder: null, relative_path: '' });
  await dialog.getByRole('button', { name: 'Close dialog' }).click();
  await expect(dialog).toHaveCount(0);
  await page
    .getByRole('complementary')
    .getByRole('button', { name: /A folder with a long descriptive name/ })
    .click();
  await page.keyboard.press('u');
  await expect(dialog.getByRole('combobox', { name: 'Destination folder' })).toHaveText(
    'A folder with a long descriptive name'
  );
  expect(errors).toEqual([]);
});

async function pasteImage(page: Page, name: string, target = 'body') {
  return page.evaluate(
    ({ name, target }) => {
      const canvas = document.createElement('canvas');
      canvas.width = 40;
      canvas.height = 30;
      const data = atob(canvas.toDataURL('image/png').split(',')[1]);
      const file = new File([Uint8Array.from(data, (c) => c.charCodeAt(0))], name, {
        type: 'image/png'
      });
      const transfer = new DataTransfer();
      transfer.items.add(file);
      const event = new ClipboardEvent('paste', {
        clipboardData: transfer,
        bubbles: true,
        cancelable: true
      });
      document.querySelector(target)!.dispatchEvent(event);
      return event.defaultPrevented;
    },
    { name, target }
  );
}

test('clipboard images append to the upload queue and text fields keep normal paste', async ({
  page
}) => {
  const errors = await mockApp(page);
  await mockUploads(page);
  expect(await pasteImage(page, 'first.png')).toBe(true);
  const dialog = page.getByRole('dialog', { name: 'Add to your library' });
  await expect(dialog.getByText('first.png', { exact: true })).toBeVisible();
  expect(await pasteImage(page, 'second.png')).toBe(true);
  await expect(dialog.getByText('second.png', { exact: true })).toBeVisible();
  await expect(dialog.locator('.upload-item')).toHaveCount(2);
  await dialog.getByText('Import from a URL', { exact: false }).click();
  expect(await pasteImage(page, 'ignored.png', 'input[type=url]')).toBe(false);
  await expect(dialog.locator('.upload-item')).toHaveCount(2);
  await page.evaluate(() =>
    Object.defineProperty(navigator.clipboard, 'read', {
      configurable: true,
      value: async () => {
        throw new DOMException('Denied', 'NotAllowedError');
      }
    })
  );
  await dialog.getByRole('button', { name: 'Paste images', exact: true }).click();
  await expect(page.getByText(/Clipboard access was blocked/)).toBeVisible();
  expect(errors).toEqual([]);
});

test('clipboard button opens images in the editor without uploading them', async ({ page }) => {
  const errors = await mockApp(page);
  await navigate(page, 'Image editor');
  const uploads: string[] = [];
  page.on('request', (request) => {
    if (request.method() === 'POST' && request.url().includes('/uploads'))
      uploads.push(request.url());
  });
  await page.evaluate(() =>
    Object.defineProperty(navigator.clipboard, 'read', {
      configurable: true,
      value: async () => {
        const canvas = document.createElement('canvas');
        canvas.width = 320;
        canvas.height = 200;
        const ctx = canvas.getContext('2d')!;
        ctx.fillStyle = '#b7a1ff';
        ctx.fillRect(0, 0, 320, 200);
        const blob = await new Promise<Blob>((resolve) =>
          canvas.toBlob((blob) => resolve(blob!), 'image/png')
        );
        return [new ClipboardItem({ 'image/png': blob })];
      }
    })
  );
  await page.getByRole('button', { name: 'Paste image', exact: true }).click();
  await expect(page.getByLabel('Image editing canvas', { exact: true })).toBeVisible();
  await expect(page.getByText('320 × 200 px · 0 regions', { exact: true })).toBeVisible();
  expect(uploads).toEqual([]);
  expect(errors).toEqual([]);
});

for (const width of [1440, 390]) {
  test(`upload dialog URL import fits at ${width}px with visible footer actions`, async ({
    page
  }) => {
    await page.setViewportSize({ width, height: 900 });
    const errors = await mockApp(page);
    await mockUploads(page);
    await pasteImage(page, 'clipboard-preview.png');
    const dialog = page.getByRole('dialog', { name: 'Add to your library' });
    await dialog.locator('summary').filter({ hasText: 'Import from a URL' }).click();
    await dialog
      .getByRole('textbox', { name: 'Remote image URL' })
      .fill('https://images.example.test/photo.png');
    await dialog
      .getByRole('button', { name: 'Import image', exact: true })
      .scrollIntoViewIfNeeded();
    const bounds = await dialog.boundingBox();
    expect(bounds!.x).toBeGreaterThanOrEqual(0);
    expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(width);
    const footer = await dialog.locator('.upload-footer').boundingBox();
    expect(footer!.y + footer!.height).toBeLessThanOrEqual(900);
    const field = await dialog.getByRole('textbox', { name: 'Remote image URL' }).boundingBox();
    const button = await dialog
      .getByRole('button', { name: 'Import image', exact: true })
      .boundingBox();
    if (width === 390) expect(button!.y).toBeGreaterThanOrEqual(field!.y + field!.height);
    expect(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await page.screenshot({ path: `test-results/upload-url-${width}.png` });
    expect(errors).toEqual([]);
  });
}

test('ShareX custom expiry saves days and hours, survives reopening, and can be disabled', async ({
  page
}) => {
  const errors = await mockApp(page);
  const saved: Record<string, unknown>[] = [];
  await page.route('**/api/v1/profiles/profile', async (route) => {
    saved.push(route.request().postDataJSON());
    await route.fulfill({ json: { success: true } });
  });
  await navigate(page, 'ShareX integration');
  await page.getByRole('button', { name: 'Configure', exact: true }).click();
  await page.getByRole('combobox', { name: 'ShareX auto-delete' }).click();
  await page.getByRole('option', { name: 'After a custom duration', exact: true }).click();
  await page.getByRole('spinbutton', { name: 'Delete after', exact: true }).fill('7');
  await page.screenshot({ path: 'test-results/sharex-expiry-desktop.png' });
  await page.setViewportSize({ width: 390, height: 900 });
  await page
    .getByRole('spinbutton', { name: 'Delete after', exact: true })
    .scrollIntoViewIfNeeded();
  expect(await page.getByRole('dialog').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(
    true
  );
  await expect(page.getByRole('button', { name: 'Save profile', exact: true })).toBeInViewport();
  await page.screenshot({ path: 'test-results/sharex-expiry-mobile.png' });
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.route('**/api/v1/profiles', (route) =>
    route.fulfill({
      json: [
        {
          id: 'profile',
          name: 'Desktop captures',
          folder_id: null,
          collection_id: null,
          visibility: 'unlisted',
          tags: [],
          date_routing: 'none',
          expires_hours: null,
          max_size: 20971520,
          revoked_at: null,
          last_used_at: null,
          upload_count: 3,
          options: {},
          ...saved.at(-1)
        }
      ]
    })
  );
  await page.getByRole('button', { name: 'Save profile', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(saved.at(-1)?.expires_hours).toBe(168);
  await page.getByRole('button', { name: 'Configure', exact: true }).click();
  await expect(page.getByRole('spinbutton', { name: 'Delete after', exact: true })).toHaveValue(
    '7'
  );
  await page.getByRole('combobox', { name: 'Duration unit' }).click();
  await page.getByRole('option', { name: 'Hours', exact: true }).click();
  await page.getByRole('spinbutton', { name: 'Delete after', exact: true }).fill('13');
  await page.getByRole('button', { name: 'Save profile', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(saved.at(-1)?.expires_hours).toBe(13);
  await page.getByRole('button', { name: 'Configure', exact: true }).click();
  await expect(page.getByRole('spinbutton', { name: 'Delete after', exact: true })).toHaveValue(
    '13'
  );
  await expect(page.getByRole('combobox', { name: 'Duration unit' })).toHaveText('Hours');
  await page.getByRole('combobox', { name: 'ShareX auto-delete' }).click();
  await page.getByRole('option', { name: 'Off', exact: true }).click();
  await page.getByRole('button', { name: 'Save profile', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(saved.at(-1)?.expires_hours).toBeNull();
  expect(errors).toEqual([]);
});

test('effect intensity preserves transparent edges, ellipse bounds and opaque covers', async ({
  page
}) => {
  const errors = await mockApp(page);
  const result = await page.evaluate(async () => {
    const modulePath = '/src/lib/studio.ts';
    const { drawStudio } = await import(modulePath);
    const source = document.createElement('canvas');
    source.width = source.height = 64;
    const sc = source.getContext('2d')!;
    sc.fillStyle = 'rgba(240, 30, 70, 0.4)';
    sc.fillRect(0, 0, 32, 64);
    sc.fillStyle = '#3188ee';
    sc.fillRect(32, 0, 32, 64);
    const image = new Image();
    image.src = source.toDataURL();
    await image.decode();
    const canvas = document.createElement('canvas');
    const region = {
      id: 'one',
      kind: 'blur',
      shape: 'ellipse',
      x: 0,
      y: 0,
      width: 64,
      height: 64,
      size: 12,
      intensity: 100,
      intensityMode: 'blend',
      color: '#000000'
    };
    const render = (regions: unknown[]) => {
      drawStudio(canvas, image, regions);
      return canvas.getContext('2d')!.getImageData(0, 0, 64, 64).data;
    };
    const before = render([]);
    let maxDifference = 0;
    let worst = {};
    let cornersUnchanged = true;
    for (const kind of ['blur', 'motion', 'pixelate']) {
      const full = render([{ ...region, kind }]);
      const half = render([{ ...region, kind, intensity: 50 }]);
      cornersUnchanged &&= half.slice(0, 4).every((v, i) => v === before[i]);
      for (let i = 0; i < half.length; i += 4) {
        const difference = Math.abs(half[i + 3] - (before[i + 3] + full[i + 3]) / 2);
        if (difference > maxDifference)
          worst = {
            kind,
            i,
            before: Array.from(before.slice(i, i + 4)),
            full: Array.from(full.slice(i, i + 4)),
            half: Array.from(half.slice(i, i + 4))
          };
        maxDifference = Math.max(maxDifference, difference);
        for (let c = 0; c < 3; c++) {
          const expected = (before[i + c] * before[i + 3] + full[i + c] * full[i + 3]) / 510;
          maxDifference = Math.max(
            maxDifference,
            Math.abs((half[i + c] * half[i + 3]) / 255 - expected)
          );
        }
      }
    }
    const solid = render([{ ...region, kind: 'solid', intensity: 1 }]);
    return {
      maxDifference,
      worst,
      cornersUnchanged,
      cover: Array.from(solid.slice((32 * 64 + 32) * 4, (32 * 64 + 32) * 4 + 4))
    };
  });
  expect(result.maxDifference, JSON.stringify(result)).toBeLessThanOrEqual(2);
  expect(result.cornersUnchanged).toBe(true);
  expect(result.cover).toEqual([0, 0, 0, 255]);
  expect(errors).toEqual([]);
});
