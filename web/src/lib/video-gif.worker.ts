import { lzw, paletteFor, type Frame } from './compression-codecs';
import { MAX_FILE } from './compression';
import { BlobSource, Input, MP4, VideoSampleSink } from 'mediabunny';

type Clip = {
  file: File;
  timestamps: number[];
  duration: number;
  fps: number;
  sourceWidth: number;
  sourceHeight: number;
};
type Start = {
  clip?: Clip;
  samples: Frame[];
  colors: number;
  width: number;
  height: number;
  loop: boolean;
};
type Next = { pixels: Uint8ClampedArray; until: number; last: boolean };
const le = (n: number) => [n & 255, n >> 8];
const parts: Uint8Array<ArrayBuffer>[] = [];
const lookup = new Uint8Array(32768);
let palette: number[][], previous: Uint8Array, width: number, height: number, power: number;
let delta: Uint8Array;
let lastPixels: Uint32Array | undefined;
let elapsed = 0,
  size = 1,
  encoded = 0;

function begin(options: Start) {
  ({ width, height } = options);
  palette = paletteFor(options.samples, options.colors);
  power = Math.max(1, Math.ceil(Math.log2(palette.length)));
  const table = new Uint8Array((1 << power) * 3);
  palette.forEach((rgb, i) => table.set(rgb, i * 3));
  const ascii = (text: string) => new TextEncoder().encode(text);
  parts.push(
    ascii('GIF89a'),
    new Uint8Array([...le(width), ...le(height), 0xf0 | (power - 1), 0, 0]),
    table
  );
  if (options.loop)
    parts.push(
      new Uint8Array([0x21, 0xff, 11]),
      ascii('NETSCAPE2.0'),
      new Uint8Array([3, 1, 0, 0, 0])
    );
  size += parts.reduce((sum, part) => sum + part.length, 0);
  previous = new Uint8Array(width * height);
  delta = new Uint8Array(width * height);
}

function nearest(r: number, g: number, b: number) {
  let best = Infinity,
    match = 1;
  for (let i = 1; i < palette.length; i++) {
    const color = palette[i];
    const d = (r - color[0]) ** 2 + (g - color[1]) ** 2 + (b - color[2]) ** 2;
    if (d < best) {
      best = d;
      match = i;
    }
  }
  return match;
}

function append({ pixels, until, last }: Next) {
  // The video canvas is opaque. Keep the last composited image, and transmit
  // only the changed rectangle, using transparent index zero for unchanged pixels.
  let left = width,
    right = -1,
    top = height,
    bottom = -1;
  // Most screen recordings have large static areas. Compare complete pixels
  // before palette lookup, retaining at most one extra 16 MiB RGBA buffer.
  const words = new Uint32Array(pixels.buffer, pixels.byteOffset, pixels.length / 4);
  const prior = lastPixels;
  if (pixels.byteLength <= 16 * 1024 * 1024) lastPixels = words;
  delta.fill(0);
  for (let y = 0, i = 0; y < height; y++) {
    for (let x = 0; x < width; x++, i++) {
      if (prior && prior[i] === words[i]) continue;
      const r = pixels[i * 4],
        g = pixels[i * 4 + 1],
        b = pixels[i * 4 + 2];
      const key = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
      const index = (lookup[key] ||= nearest(r, g, b));
      if (previous[i] === index) continue;
      previous[i] = delta[i] = index;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = y;
    }
  }
  if (right < 0) left = right = top = bottom = 0;
  const w = right - left + 1,
    h = bottom - top + 1;
  if (w !== width || top !== 0) {
    for (let y = 0; y < h; y++) {
      const row = (top + y) * width + left;
      delta.copyWithin(y * w, row, row + w);
    }
  }
  // Round the timeline, not each frame. At 30 fps this gives 3/4/3 cs
  // instead of accumulating a 100 ms error every second.
  const delay = Math.max(2, Math.round(until * 100) - elapsed);
  elapsed += delay;
  const descriptor = new Uint8Array([
    0x21,
    0xf9,
    4,
    5,
    ...le(delay),
    0,
    0,
    0x2c,
    ...le(left),
    ...le(top),
    ...le(w),
    ...le(h),
    0
  ]);
  const data = lzw(delta.subarray(0, w * h), Math.max(2, power));
  size += descriptor.length + data.length;
  if (size > MAX_FILE) {
    self.postMessage({ tooLarge: encoded + 1 });
    return false;
  }
  parts.push(descriptor, data);
  encoded++;
  if (last) {
    parts.push(new Uint8Array([0x3b]));
    self.postMessage({ blob: new Blob(parts, { type: 'image/gif' }), duration: elapsed / 100 });
    return false;
  }
  return true;
}

// Decode requested timestamps in presentation order. Keep the demuxer,
// decoder and canvas in this disposable worker, with no network source.
async function* decode(clip: Clip): AsyncGenerator<Uint8ClampedArray> {
  if (typeof VideoDecoder === 'undefined' || typeof OffscreenCanvas === 'undefined') return;
  const input = new Input({ source: new BlobSource(clip.file), formats: [MP4] });
  try {
    const tracks = await input.getVideoTracks();
    const track = tracks[0];
    if (tracks.length !== 1 || !(await track.canDecode())) return;
    const w = await track.getCodedWidth(),
      h = await track.getCodedHeight();
    if (
      w > 8192 ||
      h > 8192 ||
      w * h > 16000000 ||
      (await track.getDisplayWidth()) !== clip.sourceWidth ||
      (await track.getDisplayHeight()) !== clip.sourceHeight
    )
      return;
    const canvas = new OffscreenCanvas(width, height);
    const ctx = canvas.getContext('2d', { alpha: false, willReadFrequently: true });
    if (!ctx) return;
    const sink = new VideoSampleSink(track);
    for await (const sample of sink.samplesAtTimestamps(clip.timestamps)) {
      if (!sample) return;
      try {
        sample.draw(ctx, 0, 0, width, height);
      } finally {
        sample.close();
      }
      yield ctx.getImageData(0, 0, width, height).data;
    }
  } catch {
    // The browser's media element may still support this codec/container.
    // Only decode failures can resume there, never encoder errors or limits.
    return;
  } finally {
    input.dispose();
  }
}

self.onmessage = async ({ data }: MessageEvent<Start | Next>) => {
  try {
    if ('samples' in data) {
      begin(data);
      const { clip } = data;
      if (clip) {
        for await (const pixels of decode(clip)) {
          const last = encoded + 1 === clip.timestamps.length;
          const until = last ? clip.duration : (encoded + 1) / clip.fps;
          if (!append({ pixels, until, last })) return;
          self.postMessage({ progress: encoded });
        }
      }
      self.postMessage({ resumeAt: encoded });
    } else if (append(data)) self.postMessage({ ready: true });
  } catch (e) {
    self.postMessage({ error: (e as Error).message });
  }
};
