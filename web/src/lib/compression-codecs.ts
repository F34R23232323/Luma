// Small, local encoders: GIF89a LZW, PNG/APNG chunks, and store-only ZIP.
// Format references are recorded in docs/COMPRESSOR.md. No remote code or uploads.
export type Frame = { pixels: Uint8ClampedArray; delay: number };
const ascii = (s: string) => new TextEncoder().encode(s);
export function join(parts: Uint8Array[]) {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let offset = 0;
  for (const p of parts) {
    out.set(p, offset);
    offset += p.length;
  }
  return out;
}
const crcTable = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let i = 0; i < 8; i++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n >>> 0;
});
export function crc32(data: Uint8Array) {
  let crc = 0xffffffff;
  for (const value of data) crc = crcTable[(crc ^ value) & 255] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}
function be(...values: number[]) {
  const bytes = new Uint8Array(values.length * 4);
  const view = new DataView(bytes.buffer);
  values.forEach((v, i) => view.setUint32(i * 4, v));
  return bytes;
}
function chunk(type: string, data: Uint8Array) {
  const body = join([ascii(type), data]);
  return join([be(data.length), body, be(crc32(body))]);
}

// Deterministic median-cut palette, sampled across the whole clip. Index zero is transparent.
export function paletteFor(frames: Frame[], count: number): number[][] {
  const histogram = new Map<number, { rgb: number[]; count: number }>();
  const total = frames.reduce((n, f) => n + f.pixels.length / 4, 0);
  const step = Math.max(1, Math.ceil(total / 60000));
  for (const { pixels } of frames) {
    for (let i = 0; i < pixels.length; i += step * 4) {
      if (pixels[i + 3] < 128) continue;
      const key = ((pixels[i] >> 3) << 10) | ((pixels[i + 1] >> 3) << 5) | (pixels[i + 2] >> 3);
      const entry = histogram.get(key);
      if (entry) entry.count++;
      else histogram.set(key, { rgb: [pixels[i], pixels[i + 1], pixels[i + 2]], count: 1 });
    }
  }
  const boxes = [Array.from(histogram.values())];
  while (boxes.length < count - 1) {
    let pick = -1,
      channel = 0,
      best = -1;
    boxes.forEach((box, index) => {
      if (box.length < 2) return;
      for (let c = 0; c < 3; c++) {
        let low = 255,
          high = 0,
          weight = 0;
        for (const item of box) {
          low = Math.min(low, item.rgb[c]);
          high = Math.max(high, item.rgb[c]);
          weight += item.count;
        }
        const score = (high - low) * Math.sqrt(weight);
        if (score > best) {
          best = score;
          pick = index;
          channel = c;
        }
      }
    });
    if (pick < 0) break;
    const box = boxes[pick].sort((a, b) => a.rgb[channel] - b.rgb[channel]);
    const half = box.reduce((n, item) => n + item.count, 0) / 2;
    let sum = 0,
      split = 0;
    while (split < box.length - 1 && sum < half) sum += box[split++].count;
    boxes.splice(pick, 1, box.slice(0, split), box.slice(split));
  }
  return [
    [0, 0, 0],
    ...boxes
      .filter((b) => b.length)
      .map((box) => {
        const weight = box.reduce((n, item) => n + item.count, 0);
        return [0, 1, 2].map((c) =>
          Math.round(box.reduce((n, item) => n + item.rgb[c] * item.count, 0) / weight)
        );
      })
  ];
}
export function indexPixels(
  pixels: Uint8ClampedArray,
  palette: number[][],
  cache = new Map<number, number>()
) {
  const indices = new Uint8Array(pixels.length / 4);
  for (let i = 0; i < indices.length; i++) {
    const p = i * 4;
    if (pixels[p + 3] < 128) continue;
    const key = ((pixels[p] >> 3) << 10) | ((pixels[p + 1] >> 3) << 5) | (pixels[p + 2] >> 3);
    let match = cache.get(key);
    if (match === undefined) {
      let best = Infinity;
      match = 1;
      for (let c = 1; c < palette.length; c++) {
        const distance = palette[c].reduce((n, v, k) => n + (v - pixels[p + k]) ** 2, 0);
        if (distance < best) {
          best = distance;
          match = c;
        }
      }
      cache.set(key, match);
    }
    indices[i] = match;
  }
  return indices;
}
// A 12-bit prefix and 8-bit palette index uniquely address a dictionary
// entry. Reuse 2 MiB per worker and clear only the entries we populated.
let codes: Uint16Array | undefined;
const used = new Uint32Array(4096);
export function lzw(indices: Uint8Array, minimum: number) {
  const clear = 1 << minimum,
    end = clear + 1;
  let next = end + 1,
    bits = minimum + 1,
    buffer = 0,
    held = 0;
  // At most one 12-bit code per pixel plus periodic dictionary clears.
  const output = new Uint8Array(indices.length * 2 + 16);
  let length = 0;
  const dictionary = codes ??= new Uint16Array(1 << 20);
  const reset = () => {
    for (let code = end + 1; code < next; code++) dictionary[used[code]] = 0;
  };
  const write = (code: number) => {
    buffer |= code << held;
    held += bits;
    while (held >= 8) {
      output[length++] = buffer & 255;
      buffer >>>= 8;
      held -= 8;
    }
  };
  write(clear);
  let prefix = indices[0];
  for (let i = 1; i < indices.length; i++) {
    const key = prefix * 256 + indices[i],
      found = dictionary[key];
    if (found) {
      prefix = found;
      continue;
    }
    write(prefix);
    // The decoder inserts the previous entry one emitted code later than the encoder.
    if (next === 1 << bits && bits < 12) bits++;
    if (next < 4096) {
      used[next] = key;
      dictionary[key] = next++;
    } else {
      write(clear);
      reset();
      next = end + 1;
      bits = minimum + 1;
    }
    prefix = indices[i];
  }
  reset();
  write(prefix);
  if (next === 1 << bits && bits < 12) bits++;
  write(end);
  if (held) output[length++] = buffer & 255;
  const blocks = new Uint8Array(length + Math.ceil(length / 255) + 2);
  blocks[0] = minimum;
  let offset = 1;
  for (let i = 0; i < length; i += 255) {
    const block = output.subarray(i, Math.min(i + 255, length));
    blocks[offset++] = block.length;
    blocks.set(block, offset);
    offset += block.length;
  }
  return blocks;
}
export function encodeGif(
  frames: Frame[],
  width: number,
  height: number,
  colors: number,
  loop: boolean
) {
  const palette = paletteFor(frames, colors),
    power = Math.max(1, Math.ceil(Math.log2(Math.max(2, palette.length))));
  const table = new Uint8Array((1 << power) * 3);
  palette.forEach((rgb, i) => table.set(rgb, i * 3));
  const le = (n: number) => [n & 255, n >> 8];
  const parts = [
    ascii('GIF89a'),
    new Uint8Array([...le(width), ...le(height), 0xf0 | (power - 1), 0, 0]),
    table
  ];
  if (loop && frames.length > 1)
    parts.push(
      new Uint8Array([0x21, 0xff, 11]),
      ascii('NETSCAPE2.0'),
      new Uint8Array([3, 1, 0, 0, 0])
    );
  const cache = new Map<number, number>();
  for (const frame of frames) {
    parts.push(
      new Uint8Array([
        0x21,
        0xf9,
        4,
        9,
        ...le(Math.max(2, Math.round(frame.delay / 10))),
        0,
        0,
        0x2c,
        0,
        0,
        0,
        0,
        ...le(width),
        ...le(height),
        0
      ])
    );
    parts.push(lzw(indexPixels(frame.pixels, palette, cache), Math.max(2, power)));
  }
  parts.push(new Uint8Array([0x3b]));
  return new Blob([join(parts)], { type: 'image/gif' });
}
export async function encodePng(
  frames: Frame[],
  width: number,
  height: number,
  colors: number,
  loop: boolean
) {
  const indexed = colors < 256;
  const palette = indexed ? paletteFor(frames, colors) : [];
  const parts = [
    new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', join([be(width, height), new Uint8Array([8, indexed ? 3 : 6, 0, 0, 0])]))
  ];
  if (indexed) {
    parts.push(chunk('PLTE', new Uint8Array(palette.flat())), chunk('tRNS', new Uint8Array([0])));
  }
  if (frames.length > 1) parts.push(chunk('acTL', be(frames.length, loop ? 0 : 1)));
  let sequence = 0;
  const cache = new Map<number, number>();
  for (let i = 0; i < frames.length; i++) {
    if (frames.length > 1) {
      const control = new Uint8Array(26),
        view = new DataView(control.buffer);
      control.set(be(sequence++, width, height, 0, 0));
      view.setUint16(20, Math.max(1, Math.round(frames[i].delay)));
      view.setUint16(22, 1000);
      parts.push(chunk('fcTL', control)); // Full canvas, SOURCE blend, no disposal.
    }
    const pixels = indexed
      ? indexPixels(frames[i].pixels, palette, cache)
      : new Uint8Array(frames[i].pixels.buffer);
    const stride = width * (indexed ? 1 : 4),
      filtered = new Uint8Array((stride + 1) * height);
    for (let y = 0; y < height; y++) {
      // Sub filter improves truecolor compression without altering pixels.
      filtered[y * (stride + 1)] = indexed ? 0 : 1;
      for (let x = 0; x < stride; x++)
        filtered[y * (stride + 1) + 1 + x] =
          pixels[y * stride + x] - (!indexed && x >= 4 ? pixels[y * stride + x - 4] : 0);
    }
    const compressed = new Uint8Array(
      await new Response(
        new Blob([filtered]).stream().pipeThrough(new CompressionStream('deflate'))
      ).arrayBuffer()
    );
    parts.push(
      i === 0 ? chunk('IDAT', compressed) : chunk('fdAT', join([be(sequence++), compressed]))
    );
  }
  parts.push(chunk('IEND', new Uint8Array()));
  return new Blob([join(parts)], { type: frames.length > 1 ? 'image/apng' : 'image/png' });
}

export async function zipFiles(files: { name: string; blob: Blob }[]) {
  const parts: Uint8Array[] = [],
    central: Uint8Array[] = [];
  let offset = 0;
  for (const file of files) {
    const name = ascii(file.name),
      data = new Uint8Array(await file.blob.arrayBuffer());
    const local = new Uint8Array(30),
      lv = new DataView(local.buffer),
      crc = crc32(data);
    lv.setUint32(0, 0x04034b50, true);
    lv.setUint16(4, 20, true);
    lv.setUint16(6, 0x800, true);
    lv.setUint16(12, 33, true); // DOS date: 1980-01-01, without local file metadata.
    lv.setUint32(14, crc, true);
    lv.setUint32(18, data.length, true);
    lv.setUint32(22, data.length, true);
    lv.setUint16(26, name.length, true);
    const record = new Uint8Array(46),
      cv = new DataView(record.buffer);
    cv.setUint32(0, 0x02014b50, true);
    cv.setUint16(4, 20, true);
    cv.setUint16(6, 20, true);
    cv.setUint16(8, 0x800, true);
    cv.setUint16(14, 33, true);
    cv.setUint32(16, crc, true);
    cv.setUint32(20, data.length, true);
    cv.setUint32(24, data.length, true);
    cv.setUint16(28, name.length, true);
    cv.setUint32(42, offset, true);
    parts.push(local, name, data);
    central.push(record, name);
    offset += local.length + name.length + data.length;
  }
  const directory = join(central),
    end = new Uint8Array(22),
    ev = new DataView(end.buffer);
  ev.setUint32(0, 0x06054b50, true);
  ev.setUint16(8, files.length, true);
  ev.setUint16(10, files.length, true);
  ev.setUint32(12, directory.length, true);
  ev.setUint32(16, offset, true);
  return new Blob([...parts.map((p) => new Uint8Array(p)), directory, end], {
    type: 'application/zip'
  });
}
