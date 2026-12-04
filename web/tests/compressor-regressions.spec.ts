import { test, expect, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { inflateSync, crc32 } from 'node:zlib';
import { responseFor } from './preview-data.mjs';
import { chooseOption } from './dropdown';
import AxeBuilder from '@axe-core/playwright';

async function openCompressor(page: Page) {
  const errors: string[] = [],
    writes: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('request', (r) => {
    if (r.method() !== 'GET' && r.url().includes('/api/')) writes.push(r.url());
  });
  await page.route('**/api/v1/**', async (route) => {
    const url = new URL(route.request().url());
    const data = responseFor(url.pathname.replace('/api/v1', ''), url.searchParams);
    await route.fulfill({ status: data === undefined ? 404 : 200, json: data ?? {} });
  });
  await page.route(/\/(i|t)\//, (route) =>
    route.fulfill({ path: 'tests/fixtures/viewer.png', contentType: 'image/png' })
  );
  await page.goto('/');
  await expect(
    page.getByRole('button', { name: 'Open Violet horizon', exact: true })
  ).toBeVisible();
  const nav = page.getByRole('button', { name: 'Open navigation', exact: true });
  if (await nav.isVisible()) await nav.click();
  await page
    .getByRole('complementary')
    .getByRole('button', { name: 'Compressor', exact: true })
    .click();
  await expect(page.getByRole('heading', { name: 'Make room for your images.' })).toBeVisible();
  return { errors, writes };
}
async function artwork(page: Page, type = 'image/png', noisy = false) {
  const values = await page.evaluate(
    async ({ type, noisy }) => {
      const canvas = document.createElement('canvas');
      canvas.width = 512;
      canvas.height = 320;
      const ctx = canvas.getContext('2d')!;
      if (noisy) {
        const pixels = ctx.createImageData(512, 320);
        let state = 1729;
        for (let i = 0; i < pixels.data.length; i += 4) {
          for (let c = 0; c < 3; c++) {
            state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
            pixels.data[i + c] = state >>> 24;
          }
          pixels.data[i + 3] = 255;
        }
        ctx.putImageData(pixels, 0, 0);
      } else {
        ctx.fillStyle = '#24203d';
        ctx.fillRect(0, 0, 512, 320);
        ctx.fillStyle = '#b7a1ff';
        ctx.beginPath();
        ctx.arc(256, 160, 100, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = '#ffffff';
        ctx.fillRect(230, 130, 20, 20);
        ctx.fillRect(280, 130, 20, 20);
      }
      return Array.from(
        new Uint8Array(
          await (
            await new Promise<Blob>((r) => canvas.toBlob((b) => r(b!), type, 0.95))
          ).arrayBuffer()
        )
      );
    },
    { type, noisy }
  );
  return Buffer.from(values);
}
// Independent, two-frame GIF89a fixture: red 100 ms, blue 300 ms. Literal LZW codes.
const animatedGif = Buffer.from([
  ...Buffer.from('GIF89a'),
  1,
  0,
  1,
  0,
  0x80,
  0,
  0,
  255,
  0,
  0,
  0,
  0,
  255,
  0x21,
  0xf9,
  4,
  4,
  10,
  0,
  0,
  0,
  0x2c,
  0,
  0,
  0,
  0,
  1,
  0,
  1,
  0,
  0,
  2,
  2,
  0x44,
  1,
  0,
  0x21,
  0xf9,
  4,
  4,
  30,
  0,
  0,
  0,
  0x2c,
  0,
  0,
  0,
  0,
  1,
  0,
  1,
  0,
  0,
  2,
  2,
  0x4c,
  1,
  0,
  0x3b
]);
async function readResult(page: Page, filename: string) {
  const pending = page.waitForEvent('download');
  await page.getByRole('button', { name: `Download ${filename}`, exact: true }).click();
  const download = await pending;
  return { bytes: readFileSync((await download.path())!), name: download.suggestedFilename() };
}
async function decodeAnimation(page: Page, data: Buffer, type: string) {
  return page.evaluate(
    async ({ values, type }) => {
      const Decoder = (
        window as unknown as {
          ImageDecoder: new (o: unknown) => {
            tracks: { ready: Promise<void>; selectedTrack: { frameCount: number } };
            decode(o: { frameIndex: number }): Promise<{ image: VideoFrame }>;
            close(): void;
          };
        }
      ).ImageDecoder;
      const decoder = new Decoder({ data: new Uint8Array(values), type, preferAnimation: true });
      await decoder.tracks.ready;
      const result = [];
      for (let i = 0; i < decoder.tracks.selectedTrack.frameCount; i++) {
        const { image } = await decoder.decode({ frameIndex: i });
        const canvas = new OffscreenCanvas(image.displayWidth, image.displayHeight),
          ctx = canvas.getContext('2d')!;
        ctx.drawImage(image, 0, 0);
        result.push({
          width: canvas.width,
          height: canvas.height,
          duration: image.duration,
          center: Array.from(
            ctx.getImageData(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1).data
          ),
          corner: Array.from(ctx.getImageData(0, 0, 1, 1).data)
        });
        image.close();
      }
      decoder.close();
      return result;
    },
    { values: Array.from(data), type }
  );
}

for (const preset of ['Custom Your own settings', /Discord attachment/]) {
  test(`compressor automatic downloads use PNG and JPEG for ${preset}`, async ({ page }) => {
    const state = await openCompressor(page);
    await page.getByRole('button', { name: preset }).click();
    const inputs = [
      { name: 'picture.png', mimeType: 'image/png', buffer: await artwork(page) },
      // Deliberately misleading extension and MIME: actual bytes determine the output.
      { name: 'photo.webp', mimeType: 'image/webp', buffer: await artwork(page, 'image/jpeg') },
      { name: 'web.webp', mimeType: 'image/webp', buffer: await artwork(page, 'image/webp') }
    ];
    await page.getByLabel('Choose images to compress').setInputFiles(inputs);
    await page.getByRole('button', { name: 'Compress all (3)', exact: true }).click();
    await expect(page.getByText('Within target', { exact: true })).toHaveCount(3);
    const expected = ['picture-compressed.png', 'photo-compressed.jpg', 'web-compressed.png'];
    const downloads: Buffer[] = [];
    for (let i = 0; i < inputs.length; i++) {
      const result = await readResult(page, inputs[i].name);
      expect(result.name).toBe(expected[i]);
      expect(result.bytes.subarray(0, i === 1 ? 2 : 8)).toEqual(
        i === 1 ? Buffer.from([255, 216]) : Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])
      );
      downloads.push(result.bytes);
    }
    const pending = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Download 3 results as ZIP' }).click();
    const zip = readFileSync((await (await pending).path())!);
    let offset = 0;
    for (let i = 0; i < inputs.length; i++) {
      expect(zip.readUInt32LE(offset)).toBe(0x04034b50);
      const size = zip.readUInt32LE(offset + 18);
      const length = zip.readUInt16LE(offset + 26);
      expect(zip.subarray(offset + 30, offset + 30 + length).toString()).toBe(
        `${i + 1}-${expected[i]}`
      );
      expect(zip.subarray(offset + 30 + length, offset + 30 + length + size)).toEqual(downloads[i]);
      offset += 30 + length + size;
    }
    expect(state.errors).toEqual([]);
    expect(state.writes).toEqual([]);
  });
}

test('compressor bulk exports measured emoji files and a valid unique-name ZIP without uploading', async ({
  page
}) => {
  const state = await openCompressor(page);
  await page.getByLabel('Choose images to compress').setInputFiles([
    { name: 'violet.png', mimeType: 'image/png', buffer: await artwork(page) },
    { name: 'violet.jpg', mimeType: 'image/jpeg', buffer: await artwork(page, 'image/jpeg') },
    { name: 'violet.webp', mimeType: 'image/webp', buffer: await artwork(page, 'image/webp') }
  ]);
  await page.getByRole('button', { name: 'Compress all (3)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toHaveCount(3);
  const result = await readResult(page, 'violet.png');
  expect(result.name).toBe('violet-compressed.png');
  expect(result.bytes.readUInt32BE(16)).toBe(128);
  expect(result.bytes.readUInt32BE(20)).toBe(128);
  expect(result.bytes.length).toBeLessThan(256000);
  const pending = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download 3 results as ZIP' }).click();
  const zip = readFileSync((await (await pending).path())!);
  let offset = 0;
  const names: string[] = [];
  while (zip.readUInt32LE(offset) === 0x04034b50) {
    const size = zip.readUInt32LE(offset + 18),
      length = zip.readUInt16LE(offset + 26);
    names.push(zip.subarray(offset + 30, offset + 30 + length).toString());
    const file = zip.subarray(offset + 30 + length, offset + 30 + length + size);
    expect(file.subarray(1, 4).toString()).toBe('PNG');
    expect(crc32(file)).toBe(zip.readUInt32LE(offset + 14));
    expect(file.readUInt32BE(16)).toBe(128);
    offset += 30 + length + size;
  }
  expect(names).toEqual([
    '1-violet-compressed.png',
    '2-violet-compressed.png',
    '3-violet-compressed.png'
  ]);
  expect(zip.readUInt32LE(offset)).toBe(0x02014b50);
  expect(zip.readUInt32LE(zip.length - 22)).toBe(0x06054b50);
  expect(zip.readUInt16LE(zip.length - 12)).toBe(3);
  expect(state.errors).toEqual([]);
  expect(state.writes).toEqual([]);
  await page
    .getByRole('complementary')
    .getByRole('button', { name: /Unfiled images/ })
    .click();
  await page
    .getByRole('complementary')
    .getByRole('button', { name: 'Compressor', exact: true })
    .click();
  await expect(page.getByText('Within target', { exact: true })).toHaveCount(3);
  if (process.env.LUMA_COMPRESSOR_SCREENSHOTS === '1') {
    await page.waitForLoadState('networkidle');
    await page.evaluate(() => document.fonts.ready);
    await page.evaluate(() => {
      document.querySelector('main')?.scrollTo(0, 0);
      document.querySelector('aside.sidebar')?.scrollTo(0, 0);
      window.scrollTo(0, 0);
    });
    await expect(
      page.getByRole('complementary').getByRole('button', { name: 'Compressor', exact: true })
    ).toBeInViewport();
    await page.screenshot({ path: '../docs/screenshots/compressor.png', animations: 'disabled' });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.evaluate(() => {
      document.querySelector('main')?.scrollTo(0, 0);
      window.scrollTo(0, 0);
    });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true
    );
    await page.screenshot({
      path: '../docs/screenshots/mobile-compressor.png',
      animations: 'disabled'
    });
  }
});

test('compressor preserves GIF animation colors and timing and produces exact-size APNG stickers', async ({
  page
}) => {
  const state = await openCompressor(page);
  await page
    .getByLabel('Choose images to compress')
    .setInputFiles({ name: 'reaction.gif', mimeType: 'image/gif', buffer: animatedGif });
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const gif = await readResult(page, 'reaction.gif');
  expect(gif.bytes.subarray(0, 6).toString()).toBe('GIF89a');
  const frames = await decodeAnimation(page, gif.bytes, 'image/gif');
  expect(frames).toHaveLength(2);
  expect(frames.map((f) => [f.width, f.height, f.duration, f.center])).toEqual([
    [128, 128, 100000, [255, 0, 0, 255]],
    [128, 128, 300000, [0, 0, 255, 255]]
  ]);
  await page.getByRole('button', { name: /Discord sticker 320/ }).click();
  await page.getByRole('button', { name: 'Recompress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const apng = await readResult(page, 'reaction.gif');
  expect(apng.name).toBe('reaction-compressed.png');
  expect(apng.bytes.includes(Buffer.from('acTL'))).toBe(true);
  const sticker = await decodeAnimation(page, apng.bytes, 'image/png');
  expect(sticker).toHaveLength(2);
  expect(sticker.map((f) => [f.width, f.height, f.duration, f.center])).toEqual([
    [320, 320, 100000, [255, 0, 0, 255]],
    [320, 320, 300000, [0, 0, 255, 255]]
  ]);
  // Native decoder plus independent zlib decoding checks the real PNG compressed stream.
  const idat = apng.bytes.indexOf(Buffer.from('IDAT'));
  const raw = inflateSync(
    apng.bytes.subarray(idat + 4, idat + 4 + apng.bytes.readUInt32BE(idat - 4))
  );
  expect(raw.length).toBe(320 * (320 * 4 + 1));
  await page.getByLabel('Clip start (sec)').fill('0.1');
  await page.getByLabel('Clip length (sec)').fill('0.2');
  await page.getByRole('button', { name: 'Recompress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const trimmed = await readResult(page, 'reaction.gif');
  const single = await decodeAnimation(page, trimmed.bytes, 'image/png');
  expect(single).toHaveLength(1);
  expect(single[0].center).toEqual([0, 0, 255, 255]);
  expect(state.errors).toEqual([]);
  expect(state.writes).toEqual([]);
});

test('compressor handles LZW dictionary growth and honest over-target results', async ({
  page
}) => {
  await openCompressor(page);
  await page.getByRole('button', { name: 'Custom Your own settings' }).click();
  await chooseOption(page.getByRole('combobox', { name: 'Output format' }), 'gif');
  await page.getByLabel('Target size (KiB)').fill('1');
  await page.getByLabel('Automatically try to fit the target').uncheck();
  await page.getByLabel('Choose images to compress').setInputFiles({
    name: 'noise.png',
    mimeType: 'image/png',
    buffer: await artwork(page, 'image/png', true)
  });
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(page.getByText('Over target', { exact: true })).toBeVisible();
  const gif = await readResult(page, 'noise.png');
  expect(gif.bytes.length).toBeGreaterThan(1024);
  const decoded = await decodeAnimation(page, gif.bytes, 'image/gif');
  expect(decoded).toHaveLength(1);
  expect(decoded[0].width).toBe(512);
  expect(decoded[0].height).toBe(320);
  expect(decoded[0].center[3]).toBe(255);
  expect(decoded[0].corner[3]).toBe(255);
  await page.getByLabel('Automatically try to fit the target').check();
  await page.getByRole('button', { name: 'Recompress all (1)', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Recompress all (1)', exact: true })).toBeEnabled();
  const smaller = await readResult(page, 'noise.png');
  expect(smaller.bytes.length).toBeLessThan(gif.bytes.length);
  await decodeAnimation(page, smaller.bytes, 'image/gif');
});

test('compressor rejects unsafe formats and malformed inputs, retries, cancels and stays responsive on mobile', async ({
  page
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const state = await openCompressor(page);
  await page.getByLabel('Choose images to compress').setInputFiles([
    {
      name: 'fake.png',
      mimeType: 'image/png',
      buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"/>')
    },
    { name: 'valid.png', mimeType: 'image/png', buffer: await artwork(page) }
  ]);
  await page.getByRole('button', { name: 'Compress all (2)', exact: true }).click();
  await expect(page.getByText(/Choose a valid PNG\/APNG/)).toBeVisible();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.getByRole('button', { name: 'Retry fake.png', exact: true }).click();
  await expect(page.getByText(/Choose a valid PNG\/APNG/)).toBeVisible();
  await page.getByRole('button', { name: 'Clear batch' }).click();
  await page.getByLabel('Choose images to compress').setInputFiles(
    Array.from({ length: 20 }, (_, i) => ({
      name: `batch-${i}.png`,
      mimeType: 'image/png',
      buffer: readFileSync('tests/fixtures/viewer.png')
    }))
  );
  await page.getByRole('button', { name: 'Compress all (20)', exact: true }).click();
  await page.getByRole('button', { name: 'Cancel compression' }).click();
  await expect(page.getByText('Cancelled — ready to retry').first()).toBeVisible();
  await expect(page.getByRole('button', { name: 'Clear batch' })).toBeEnabled();
  expect(state.errors).toEqual([]);
  expect(state.writes).toEqual([]);
});

test('compressor preserves transparent padding, flattens JPEG with a matte and encodes WebP', async ({
  page
}) => {
  await openCompressor(page);
  await page
    .getByLabel('Choose images to compress')
    .setInputFiles({ name: 'wide.png', mimeType: 'image/png', buffer: await artwork(page) });
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const png = await readResult(page, 'wide.png');
  const padded = await decodeAnimation(page, png.bytes, 'image/png');
  expect(padded[0].corner[3]).toBe(0);
  expect(padded[0].center[3]).toBe(255);
  const compare = page.getByRole('region', { name: 'Compression preview' });
  await compare.getByRole('button', { name: 'Original', exact: true }).click();
  await compare.getByRole('button', { name: 'Compressed', exact: true }).click();
  const compareBounds = (await compare.boundingBox())!;
  const toggleBounds = (await compare
    .getByRole('button', { name: 'Compressed', exact: true })
    .boundingBox())!;
  expect(toggleBounds.x + toggleBounds.width).toBeLessThanOrEqual(
    compareBounds.x + compareBounds.width
  );
  await page.getByRole('button', { name: 'Custom Your own settings' }).click();
  await page.getByLabel('Width (px)', { exact: true }).fill('128');
  await page.getByLabel('Height (px)', { exact: true }).fill('128');
  await chooseOption(page.getByRole('combobox', { name: 'Image fit' }), 'contain');
  await chooseOption(page.getByRole('combobox', { name: 'Output format' }), 'jpeg');
  await page.getByRole('button', { name: 'Recompress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const jpeg = await readResult(page, 'wide.png');
  expect(jpeg.name).toMatch(/\.jpg$/);
  expect(jpeg.bytes.subarray(0, 2)).toEqual(Buffer.from([255, 216]));
  const flattened = await decodeAnimation(page, jpeg.bytes, 'image/jpeg');
  expect(flattened[0].corner).toEqual([255, 255, 255, 255]);
  await chooseOption(page.getByRole('combobox', { name: 'Output format' }), 'webp');
  await page.getByRole('button', { name: 'Recompress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const webp = await readResult(page, 'wide.png');
  expect(webp.bytes.subarray(8, 12).toString()).toBe('WEBP');
  expect((await decodeAnimation(page, webp.bytes, 'image/webp'))[0].corner[3]).toBe(0);
  const scan = await new AxeBuilder({ page }).include('.compressor').analyze();
  expect(scan.violations).toEqual([]);
});

test('compressor applies frame-rate and clip budgets, refuses silent flattening and accepts APNG input', async ({
  page
}) => {
  await openCompressor(page);
  await page.getByRole('button', { name: /Discord sticker 320/ }).click();
  await page
    .getByLabel('Choose images to compress')
    .setInputFiles({ name: 'clip.gif', mimeType: 'image/gif', buffer: animatedGif });
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const apng = await readResult(page, 'clip.gif');
  await page.getByRole('button', { name: 'Clear batch' }).click();
  await page
    .getByLabel('Choose images to compress')
    .setInputFiles({ name: 'clip.png', mimeType: 'image/png', buffer: apng.bytes });
  await page.getByRole('button', { name: /Discord emoji 128/ }).click();
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  expect(
    await decodeAnimation(page, (await readResult(page, 'clip.png')).bytes, 'image/gif')
  ).toHaveLength(2);
  await page.getByRole('button', { name: 'Custom Your own settings' }).click();
  await chooseOption(page.getByRole('combobox', { name: 'Output format' }), 'jpeg');
  await page.getByRole('button', { name: 'Recompress all (1)', exact: true }).click();
  await expect(page.getByText(/Choose GIF or APNG to keep animation/)).toBeVisible();
  await chooseOption(page.getByRole('combobox', { name: 'Output format' }), 'gif');
  await page.getByLabel('Maximum FPS').fill('1');
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  const sampled = await decodeAnimation(
    page,
    (await readResult(page, 'clip.png')).bytes,
    'image/gif'
  );
  expect(sampled).toHaveLength(1);
  expect(sampled[0].duration).toBe(400000);
  await page.getByLabel('Clip start (sec)').fill('5');
  await page.getByRole('button', { name: 'Recompress all (1)', exact: true }).click();
  await expect(page.getByText('The clip start is past the end of this animation.')).toBeVisible();
  await page.getByLabel('Keep animation', { exact: true }).uncheck();
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(page.getByText('Within target', { exact: true })).toBeVisible();
  expect(
    await decodeAnimation(page, (await readResult(page, 'clip.png')).bytes, 'image/gif')
  ).toHaveLength(1);
});

test('compressor bounds bulk admission and rejects oversized image dimensions before decoding', async ({
  page
}) => {
  await openCompressor(page);
  const huge = Buffer.from(readFileSync('tests/fixtures/viewer.png'));
  huge.writeUInt32BE(9000, 16);
  await page.getByLabel('Choose images to compress').setInputFiles([
    { name: 'huge.png', mimeType: 'image/png', buffer: huge },
    { name: 'oversize.png', mimeType: 'image/png', buffer: Buffer.alloc(20 * 1024 * 1024 + 1) }
  ]);
  await expect(page.getByRole('alert')).toContainText('at most 20 MiB');
  await page.getByRole('button', { name: 'Compress all (1)', exact: true }).click();
  await expect(
    page.getByText('Input exceeds 8,192 pixels per side or 16 megapixels.')
  ).toBeVisible();
  await page.getByRole('button', { name: 'Clear batch' }).click();
  await page.getByLabel('Choose images to compress').setInputFiles(
    Array.from({ length: 51 }, (_, i) => ({
      name: `${i}.gif`,
      mimeType: 'image/gif',
      buffer: animatedGif
    }))
  );
  await expect(page.getByRole('alert')).toContainText('up to 50 files');
  await expect(
    page.getByRole('list', { name: 'Compression queue' }).getByRole('listitem')
  ).toHaveCount(50);
});
