import { test, expect, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { responseFor, images, user } from './preview-data.mjs';

const clip = {
  id: '11111111-1111-4111-8111-111111111111',
  filename: 'motion.mp4',
  mime: 'video/mp4',
  kind: 'video',
  size: 18576,
  created_at: '2026-12-05T12:00:00Z',
  shared: false
};
const media = [
  clip,
  {
    ...clip,
    id: '22222222-2222-4222-8222-222222222222',
    filename: 'soundtrack.wav',
    kind: 'audio',
    mime: 'audio/wav'
  },
  {
    ...clip,
    id: '33333333-3333-4333-8333-333333333333',
    filename: 'notes.pdf',
    kind: 'document',
    mime: 'application/pdf'
  }
];

// Count seeks on the detached converter, excluding the visible library previews.
async function watchSeeks(page: Page) {
  await page.addInitScript(() => {
    const create = document.createElement.bind(document);
    document.createElement = ((tag: string, options?: ElementCreationOptions) => {
      const el = create(tag, options);
      if (el instanceof HTMLVideoElement) el.addEventListener('seeking', () => {
        if (!el.isConnected) {
          const root = document.documentElement;
          root.dataset.seeks = String(Number(root.dataset.seeks || 0) + 1);
        }
      });
      return el;
    }) as typeof document.createElement;
  });
  return () => page.evaluate(() => Number(document.documentElement.dataset.seeks || 0));
}

test('one click shares the full HD MP4 at source cadence beyond the old buffered limit', async ({ page, context }) => {
  const { errors, uploads, bodies } = await mock(page, 'hd-screen.mp4');
  const seeks = await watchSeeks(page);
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/');
  await page.getByRole('button', { name: 'Create unlisted GIF link', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await expect(editor.getByLabel('Unlisted media link')).toHaveValue(/gif-result.gif$/, { timeout: 35000 });
  expect(await seeks()).toBeLessThanOrEqual(7);
  expect(uploads[0].options).toMatchObject({ format: 'gif', visibility: 'unlisted', use_folder_defaults: false });
  expect(Buffer.concat(bodies).subarray(0, 6).toString()).toBe('GIF89a');
  await editor.getByRole('button', { name: 'Copy GIF link' }).click();
  await expect(editor.getByRole('status')).toHaveText('Link copied.');
  expect(uploads).toHaveLength(1);
  const decoded = await editor.getByAltText('Converted video output').evaluate(async (img: HTMLImageElement, encoded) => {
    const data = Uint8Array.from(atob(encoded), c => c.charCodeAt(0));
    const decoder = new (window as any).ImageDecoder({ data, type: 'image/gif', preferAnimation: true });
    await decoder.tracks.ready;
    const count = decoder.tracks.selectedTrack.frameCount;
    const canvas = document.createElement('canvas');
    canvas.width = 1920;
    canvas.height = 1;
    const ctx = canvas.getContext('2d')!;
    let duration = 0;
    const positions = new Set<number>();
    for (let frameIndex = 0; frameIndex < count; frameIndex++) {
      const { image } = await decoder.decode({ frameIndex });
      duration += image.duration;
      ctx.drawImage(image, 0, 290, 1920, 1, 0, 0, 1920, 1);
      const row = ctx.getImageData(0, 0, 1920, 1).data;
      positions.add(row.findIndex((v, i) => i % 4 === 0 && v > 140) / 4);
      image.close();
    }
    decoder.close();
    return [img.naturalWidth, img.naturalHeight, count, duration, positions.size];
  }, Buffer.concat(bodies).toString('base64'));
  expect(decoded).toEqual([1920, 1080, 63, 2100000, 63]);
  expect(errors).toEqual([]);
});

test('MP4 conversion falls back when WebCodecs is unavailable', async ({ page }) => {
  const { errors, uploads } = await mock(page);
  const seeks = await watchSeeks(page);
  await page.addInitScript(() => Object.defineProperty(window, 'VideoDecoder', { value: undefined }));
  await page.goto('/workspace/editor');
  await page.getByRole('button', { name: 'Video & GIF editor', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await editor.getByLabel('Choose video to edit').setInputFiles('tests/fixtures/video-test.mp4');
  await editor.getByRole('button', { name: 'Convert to GIF', exact: true }).click();
  await expect(editor.locator('.result')).toContainText('20 frames');
  expect(await seeks()).toBeGreaterThan(7);
  expect(uploads).toHaveLength(0);
  expect(errors).toEqual([]);
});

test('MP4 link timeout and cancellation are distinct, stop before upload and allow retry', async ({ page }) => {
  const { errors, uploads } = await mock(page);
  await page.goto('/workspace/editor');
  await page.getByRole('button', { name: 'Video & GIF editor', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await editor.getByLabel('Choose video to edit').setInputFiles('tests/fixtures/hd-screen.mp4');
  await page.clock.install();
  const share = editor.getByRole('button', { name: 'Create unlisted GIF link' });
  await share.click();
  await expect(editor.getByRole('status')).toContainText('Creating GIF');
  await page.clock.fastForward(91000);
  await expect(editor.getByRole('alert')).toContainText('90-second limit');
  await share.click();
  await editor.getByRole('button', { name: 'Cancel conversion' }).click();
  await expect(editor.getByRole('alert')).toHaveText('Video conversion cancelled.');
  expect(uploads).toHaveLength(0);
  await editor.getByRole('button', { name: 'Fast', exact: true }).click();
  await share.click();
  await expect(editor.getByLabel('Unlisted media link')).toHaveValue(/gif-result.gif$/);
  expect(uploads).toHaveLength(1);
  expect(errors).toEqual([]);
});

test('local MP4 uses source settings, reuses the result and keeps a selectable link on clipboard denial', async ({ page }) => {
  const { uploads } = await mock(page);
  await page.goto('/workspace/editor');
  await page.getByRole('button', { name: 'Video & GIF editor', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await editor.getByLabel('Choose video to edit').setInputFiles('tests/fixtures/video-test.mp4');
  await expect(editor.getByLabel('Video frame rate')).toHaveValue('10');
  await expect(editor.getByLabel('Video clip duration')).toHaveValue('2');
  await editor.getByRole('button', { name: 'Fast', exact: true }).click();
  await editor.getByRole('button', { name: 'Source', exact: true }).click();
  await expect(editor.getByLabel('Video output size')).toHaveValue('160');
  expect(uploads).toHaveLength(0);
  await page.evaluate(() => Object.defineProperty(navigator, 'clipboard', { value: undefined }));
  await editor.getByRole('button', { name: 'Create unlisted GIF link' }).click();
  await expect(editor.getByLabel('Unlisted media link')).toHaveValue(/gif-result.gif$/);
  await expect(editor.getByRole('alert')).toContainText('copy it manually');
  await editor.getByLabel('Video clip duration').fill('1');
  await editor.getByRole('button', { name: 'Create unlisted GIF link' }).click();
  await expect(editor.locator('.result')).toContainText('10 frames');
  await expect.poll(() => uploads.length).toBe(2);
});

test('long recordings require an explicit trim and stream more than 500 GIF frames', async ({ page }) => {
  const { uploads, errors } = await mock(page, 'long-screen.mp4');
  await page.goto('/workspace/files?file=' + clip.id);
  await page.getByRole('button', { name: 'Create unlisted GIF link', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await expect(editor.getByRole('alert')).toContainText('Pick up to 30 seconds');
  expect(uploads).toHaveLength(0);
  await editor.getByLabel('Video clip duration').fill('17');
  await editor.getByRole('button', { name: 'Create unlisted GIF link' }).click();
  await expect(editor.getByLabel('Unlisted media link')).toHaveValue(/gif-result.gif$/, { timeout: 35000 });
  await expect(editor.locator('.result')).toContainText('510 frames');
  expect(uploads).toHaveLength(1);
  expect(errors).toEqual([]);
});

test('unlisted GIF actions require sharing permission', async ({ page }) => {
  const { uploads } = await mock(page);
  await page.route('**/api/v1/auth/me', route => route.fulfill({
    json: { ...user, role: 'user', permissions: ['library', 'upload'] }
  }));
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Edit / make GIF', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Create unlisted GIF link' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Edit / make GIF', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await expect(editor.getByLabel('Video output size')).toHaveValue('160');
  await expect(editor.getByRole('button', { name: 'Create unlisted GIF link' })).toHaveCount(0);
  expect(uploads).toHaveLength(0);
});

test('GIF library preview plays the original animation without opening it', async ({ page }) => {
  await mock(page);
  const gif = { ...images[0], extension: 'gif', mime: 'image/gif', frames: 2, width: 1, height: 1 };
  await page.route('**/api/v1/images?*', (route) => route.fulfill({ json: { images: [gif], total: 1 } }));
  // Synthetic looping red/blue GIF, with a 100 ms delay on each frame.
  const body = Buffer.from('47494638396101000100800000ff00000000ff21ff0b4e45545343415045322e30030100000021f904000a0000002c000000000100010000020244010021f904000a0000002c00000000010001000002024c01003b', 'hex');
  await page.route(`**/i/${gif.id}.gif`, (route) => route.fulfill({ body, contentType: 'image/gif' }));
  await page.goto('/');
  const image = page.getByRole('button', { name: 'Open Violet horizon', exact: true }).locator('img');
  await expect(image).toHaveAttribute('src', `/i/${gif.id}.gif`, { timeout: 15000 });
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth === 1)).toBe(true);
  const first = (await image.screenshot()).toString('base64');
  await expect.poll(async () => (await image.screenshot()).toString('base64') !== first).toBe(true);
});

test('video output tabs, presets, playhead capture and reusable unlisted links', async ({ page, context }) => {
  const { errors, uploads } = await mock(page);
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/workspace/editor');
  await page.getByRole('button', { name: 'Video & GIF editor', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await editor.getByLabel('Choose video to edit').setInputFiles('tests/fixtures/video-test.mp4');
  await editor.getByRole('button', { name: 'Fast', exact: true }).click();
  await expect(editor.getByLabel('Video output size')).toHaveValue('320');
  await expect(editor.getByLabel('Video frame rate')).toHaveValue('8');
  await editor.locator('.stage video').evaluate((video: HTMLVideoElement) => new Promise<void>((resolve) => {
    video.addEventListener('seeked', () => resolve(), { once: true }); video.currentTime = 0.5;
  }));
  await editor.getByRole('button', { name: 'Use playhead' }).click();
  await expect(editor.getByLabel('Video clip start')).toHaveValue('0.5');
  await editor.getByRole('button', { name: 'APNG', exact: true }).click();
  await editor.getByRole('button', { name: 'Convert to APNG', exact: true }).click();
  await expect(editor.getByRole('button', { name: 'Download APNG' })).toBeVisible({ timeout: 30000 });
  const download = page.waitForEvent('download');
  await editor.getByRole('button', { name: 'Download APNG' }).click();
  const bytes = readFileSync((await (await download).path())!);
  expect(bytes.subarray(1,4).toString()).toBe('PNG');
  const control = bytes.indexOf(Buffer.from('acTL'));
  expect(control).toBeGreaterThan(0);
  expect(bytes.readUInt32BE(control + 4)).toBeGreaterThan(1);
  await editor.getByRole('button', { name: 'Save unlisted & copy link' }).click();
  const link = editor.getByLabel('Unlisted media link');
  await expect(link).toHaveValue(/\/i\/gif-result.gif$/);
  expect(uploads[0].options).toMatchObject({ visibility: 'unlisted', format: 'png' });
  await editor.getByRole('button', { name: 'Copy link', exact: true }).click();
  expect(uploads).toHaveLength(1);
  await editor.getByRole('button', { name: 'Frame capture', exact: true }).click();
  await editor.getByRole('button', { name: 'Capture PNG frame', exact: true }).click();
  await expect(editor.getByRole('button', { name: 'Download PNG' })).toBeVisible();
  await expect(link).toHaveCount(0);
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(errors).toEqual([]);
});
async function mock(page: Page, fixture = 'video-test.mp4') {
  const wav = Buffer.alloc(1644);
  wav.write('RIFF'); wav.writeUInt32LE(1636, 4); wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(8000, 24); wav.writeUInt32LE(16000, 28); wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34); wav.write('data', 36); wav.writeUInt32LE(1600, 40);
  const errors: string[] = [],
    uploads: any[] = [],
    bodies: Buffer[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.route('**/api/v1/**', async (route) => {
    const u = new URL(route.request().url()),
      p = u.pathname.replace('/api/v1', ''),
      method = route.request().method();
    if (p === '/files')
      return route.fulfill({
        json: {
          files: media.filter((f) => f.filename.includes(u.searchParams.get('q') || '')),
          more: false
        }
      });
    if (p === `/files/${clip.id}`) return route.fulfill({ json: clip });
    if (p === `/files/${clip.id}/content`)
      return route.fulfill({ path: `tests/fixtures/${fixture}`, contentType: 'video/mp4' });
    if (p === `/files/${media[1].id}/content`)
      return route.fulfill({ body: wav, contentType: 'audio/wav' });
    if (p === '/uploads' && method === 'POST') {
      uploads.push(route.request().postDataJSON());
      return route.fulfill({ json: { id: 'gif-session' } });
    }
    if (p === '/uploads/gif-session' && method === 'PATCH') {
      bodies.push(route.request().postDataBuffer()!);
      return route.fulfill({ json: { offset: bodies.reduce((n, b) => n + b.length, 0) } });
    }
    if (p === '/uploads/gif-session/complete')
      return route.fulfill({ json: { id: 'gif-result', url: '/i/gif-result.gif' } });
    const data = responseFor(p, u.searchParams);
    return route.fulfill({ status: data === undefined ? 404 : 200, json: data ?? {} });
  });
  await page.route(/\/(i|t)\//, (route) =>
    route.fulfill({ path: 'tests/fixtures/viewer.png', contentType: 'image/png' })
  );
  return { errors, uploads, bodies };
}

test('library video opens editor, exports a real trimmed GIF, saves privately and captures an editable frame', async ({
  page
}) => {
  const { errors, uploads, bodies } = await mock(page);
  await page.goto('/');
  await expect(
    page.getByRole('button', { name: 'Open Violet horizon', exact: true })
  ).toBeVisible({ timeout: 15000 });
  await expect(page.getByRole('button', { name: 'Open media motion.mp4' })).toBeVisible();
  const preview = page.getByRole('button', { name: 'Open media motion.mp4' }).locator('video');
  await preview.scrollIntoViewIfNeeded();
  await expect.poll(() => preview.evaluate((video: HTMLVideoElement) => {
    const canvas = document.createElement('canvas');
    canvas.width = 160;
    canvas.height = 90;
    const context = canvas.getContext('2d')!;
    context.drawImage(video, 0, 0);
    const pixels = context.getImageData(0, 0, 160, 90).data;
    return {
      decoded: video.readyState >= 2,
      width: video.videoWidth,
      paused: video.paused,
      painted: pixels.some((value, index) => index % 4 !== 3 && value > 50)
    };
  })).toEqual({ decoded: true, width: 160, paused: true, painted: true });
  await page.screenshot({ path: '../docs/screenshots/media-library.png', fullPage: true });
  await page.getByRole('button', { name: 'Open media motion.mp4' }).click();
  await page.getByRole('dialog', { name: 'motion.mp4' }).getByRole('button', { name: 'Edit video / make GIF', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await expect(editor.getByText('motion.mp4', { exact: false })).toBeVisible();
  await editor.getByLabel('Video clip start').fill('0.5');
  await editor.getByLabel('Video clip duration').fill('1');
  await editor.getByLabel('Video frame rate').fill('5');
  await editor.getByRole('button', { name: 'Convert to GIF', exact: true }).click();
  await expect(editor.getByRole('button', { name: 'Download GIF' })).toBeVisible({
    timeout: 30000
  });
  const gifDownload = page.waitForEvent('download');
  await editor.getByRole('button', { name: 'Download GIF' }).click();
  const gifBytes = readFileSync((await (await gifDownload).path())!);
  const frames = await page.evaluate(async (values) => {
    const bytes = new Uint8Array(values);
    const Decoder = (window as any).ImageDecoder;
    const decoder = new Decoder({ data: bytes, type: 'image/gif', preferAnimation: true });
    await decoder.tracks.ready;
    const count = decoder.tracks.selectedTrack.frameCount;
    const hashes: number[] = [];
    let duration = 0;
    for (let i = 0; i < count; i++) {
      const { image } = await decoder.decode({ frameIndex: i });
      duration += image.duration;
      const canvas = document.createElement('canvas');
      canvas.width = image.displayWidth;
      canvas.height = image.displayHeight;
      const ctx = canvas.getContext('2d')!;
      ctx.drawImage(image, 0, 0);
      hashes.push(
        ctx
          .getImageData(0, 0, canvas.width, canvas.height)
          .data.reduce((n, v) => (Math.imul(n, 31) + v) | 0, 0)
      );
      image.close();
    }
    decoder.close();
    return {
      signature: String.fromCharCode(...bytes.slice(0, 6)),
      count,
      duration,
      distinct: new Set(hashes).size
    };
  }, Array.from(gifBytes));
  expect(frames).toMatchObject({ signature: 'GIF89a', count: 5, duration: 1000000 });
  expect(frames.distinct).toBeGreaterThan(1);
  await editor.getByRole('button', { name: 'Save to image library' }).click();
  await expect(
    editor.getByText('Saved privately to the image library.', { exact: true })
  ).toBeVisible();
  expect(uploads[0].options).toMatchObject({
    format: 'gif',
    visibility: 'private',
    retain_metadata: false
  });
  expect(Buffer.concat(bodies).subarray(0, 6).toString()).toBe('GIF89a');
  await editor.locator('.stage video').evaluate(async (video: HTMLVideoElement) => { await video.play(); video.pause(); });
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({ path: '../docs/screenshots/video-editor.png', fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.evaluate(() => window.scrollTo(0, 0));
  expect(await page.evaluate(() => window.document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({ path: '../docs/screenshots/video-editor-mobile.png', fullPage: true });
  await editor.getByRole('button', { name: 'Capture PNG frame' }).click();
  await expect(editor.getByRole('button', { name: 'Download PNG' })).toBeVisible();
  await editor.getByRole('button', { name: 'Edit captured frame' }).click();
  await expect(page.locator('.studio canvas')).toBeVisible();
  expect(errors).toEqual([]);
});

test('media library shows audio and documents, previews safely and searches filenames', async ({
  page
}) => {
  const { errors } = await mock(page);
  await page.goto('/');
  await page.getByRole('button', { name: 'Open media soundtrack.wav' }).click();
  const audio = page.getByRole('dialog', { name: 'soundtrack.wav' });
  await expect(audio.locator('audio')).toHaveAttribute('src', /22222222.*content/);
  await expect(audio.getByRole('complementary', { name: 'File details' })).toBeVisible();
  await audio.getByRole('button', { name: 'Details', exact: true }).click();
  await expect(audio.getByRole('complementary', { name: 'File details' })).toHaveCount(0);
  await audio.getByRole('button', { name: 'Details', exact: true }).click();
  await page.screenshot({ path: '../docs/screenshots/file-workspace.png', fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => window.document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(await audio.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  await page.screenshot({ path: '../docs/screenshots/file-workspace-mobile.png', fullPage: true });
  await audio.getByRole('button', { name: 'Close dialog', exact: true }).click();
  await page.getByRole('button', { name: 'Open media notes.pdf' }).click();
  const document = page.getByRole('dialog', { name: 'notes.pdf' });
  await expect(document.getByRole('link', { name: 'Download notes.pdf' })).toBeVisible();
  await expect(document.locator('iframe, embed, object')).toHaveCount(0);
  await document.getByRole('button', { name: 'Close dialog', exact: true }).click();
  await page.getByPlaceholder('Search media…', { exact: true }).fill('notes');
  await expect(page.getByRole('button', { name: 'Open media motion.mp4' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Open media notes.pdf' })).toBeVisible();
  expect(errors).toEqual([]);
});

test('local WebM conversion reports invalid clips, cancels and recovers', async ({ page }) => {
  const { errors } = await mock(page);
  await page.goto('/workspace/editor');
  await page.getByRole('button', { name: 'Video & GIF editor', exact: true }).click();
  const editor = page.getByRole('region', { name: 'Video editor', exact: true });
  await editor.getByLabel('Choose video to edit').setInputFiles('tests/fixtures/video-test.webm');
  await editor.getByLabel('Video clip start').fill('50');
  await editor.getByRole('button', { name: 'Convert to GIF', exact: true }).click();
  await expect(editor.getByRole('alert')).toContainText('past the end');
  await editor.getByLabel('Video clip start').fill('0');
  await editor.getByLabel('Video clip duration').fill('2');
  await editor.getByLabel('Video frame rate').fill('30');
  await editor.getByRole('button', { name: 'Convert to GIF', exact: true }).click();
  await editor.getByRole('button', { name: 'Cancel conversion' }).click();
  await expect(editor.getByRole('alert')).toContainText(/cancel/i);
  await editor.getByLabel('Video frame rate').fill('5');
  await editor.getByRole('button', { name: 'Convert to GIF', exact: true }).click();
  await expect(editor.getByRole('button', { name: 'Download GIF' })).toBeVisible({
    timeout: 30000
  });
  const download = page.waitForEvent('download');
  await editor.getByRole('button', { name: 'Download GIF' }).click();
  expect(
    readFileSync((await (await download).path())!)
      .subarray(0, 6)
      .toString()
  ).toBe('GIF89a');
  await editor
    .getByLabel('Choose video to edit')
    .setInputFiles({ name: 'broken.mp4', mimeType: 'video/mp4', buffer: Buffer.from('not video') });
  await editor.getByRole('button', { name: 'Convert to GIF', exact: true }).click();
  await expect(editor.getByRole('alert')).toContainText('container signature');
  expect(errors).toEqual([]);
});

test('compressor converts MP4 using its existing clip and animation controls', async ({ page }) => {
  const { errors } = await mock(page);
  await page.goto('/workspace/compressor');
  await page
    .locator('.compressor input[accept*=".mp4"]')
    .setInputFiles('tests/fixtures/video-test.mp4');
  await page.getByRole('button', { name: /Compress.*file|Compress all|Compress batch/ }).click();
  await expect(
    page.getByRole('button', { name: /Download.*video-test|Download result/ })
  ).toBeVisible({ timeout: 30000 });
  expect(errors).toEqual([]);
});
