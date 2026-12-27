import { lzw, paletteFor, type Frame } from './compression-codecs';
import { MAX_FILE } from './compression';

type Start = {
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
let elapsed = 0,
  size = 1;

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

function append({ pixels, until }: Next) {
  // The video canvas is opaque. Keep the last composited image, and transmit
  // only the changed rectangle, using transparent index zero for unchanged pixels.
  let left = width,
    right = -1,
    top = height,
    bottom = -1;
  const delta = new Uint8Array(width * height);
  for (let y = 0, i = 0; y < height; y++) {
    for (let x = 0; x < width; x++, i++) {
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
  if (size > MAX_FILE) return false;
  parts.push(descriptor, data);
  return true;
}

self.onmessage = ({ data }: MessageEvent<Start | Next>) => {
  try {
    if ('samples' in data) begin(data);
    else {
      if (!append(data)) {
        self.postMessage({ tooLarge: true });
        return;
      }
      if (data.last) {
        parts.push(new Uint8Array([0x3b]));
        self.postMessage({ blob: new Blob(parts, { type: 'image/gif' }), duration: elapsed / 100 });
        return;
      }
    }
    self.postMessage({ ready: true });
  } catch (e) {
    self.postMessage({ error: (e as Error).message });
  }
};
