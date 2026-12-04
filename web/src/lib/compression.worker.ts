import {
  MAX_FILE,
  validateSettings,
  type CompressionSettings,
  type CompressionResult
} from './compression';
import { encodeGif, encodePng, type Frame } from './compression-codecs';

type Decoder = {
  tracks: { ready: Promise<void>; selectedTrack: { frameCount: number } | null };
  decode(options: { frameIndex: number }): Promise<{ image: VideoFrame }>;
  close(): void;
};
type DecoderClass = {
  new (options: { data: ArrayBuffer; type: string; preferAnimation: boolean }): Decoder;
  isTypeSupported(type: string): Promise<boolean>;
};
const decoderClass = () => (globalThis as unknown as { ImageDecoder?: DecoderClass }).ImageDecoder;
const report = (progress: string) => self.postMessage({ progress });

// Inspect actual signatures and dimensions before allocating decoded pixels. MIME/extensions
// are hints only; never let the browser's broader SVG/AVIF/HEIC support bypass this allowlist.
export function inspect(data: ArrayBuffer) {
  const b = new Uint8Array(data),
    v = new DataView(data);
  const text = (p: number, n: number) => String.fromCharCode(...b.subarray(p, p + n));
  let width = 0,
    height = 0,
    type = '',
    animated = false;
  if (b.length >= 24 && b[0] === 137 && text(1, 7) === 'PNG\r\n\x1a\n') {
    type = 'image/png';
    width = v.getUint32(16);
    height = v.getUint32(20);
    for (let p = 8; p + 12 <= b.length;) {
      const size = v.getUint32(p);
      if (size > b.length - p - 12) throw new Error('Invalid PNG chunk.');
      if (text(p + 4, 4) === 'acTL') animated = true;
      p += size + 12;
    }
  } else if (b.length >= 10 && ['GIF87a', 'GIF89a'].includes(text(0, 6))) {
    type = 'image/gif';
    width = v.getUint16(6, true);
    height = v.getUint16(8, true);
    animated = true;
  } else if (b.length >= 30 && text(0, 4) === 'RIFF' && text(8, 4) === 'WEBP') {
    type = 'image/webp';
    const u24 = (p: number) => b[p] | (b[p + 1] << 8) | (b[p + 2] << 16);
    if (text(12, 4) === 'VP8X') {
      width = u24(24) + 1;
      height = u24(27) + 1;
      animated = !!(b[20] & 2);
    } else if (text(12, 4) === 'VP8 ') {
      width = v.getUint16(26, true) & 0x3fff;
      height = v.getUint16(28, true) & 0x3fff;
    } else if (text(12, 4) === 'VP8L' && b[20] === 0x2f) {
      const bits = v.getUint32(21, true);
      width = (bits & 0x3fff) + 1;
      height = ((bits >>> 14) & 0x3fff) + 1;
    }
  } else if (b.length >= 4 && b[0] === 255 && b[1] === 216) {
    type = 'image/jpeg';
    for (let p = 2; p + 4 < b.length;) {
      if (b[p++] !== 255) break;
      while (b[p] === 255) p++;
      const marker = b[p++];
      if (marker === 0xda || marker === 0xd9) break;
      if (marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) continue;
      const size = v.getUint16(p);
      if (size < 2 || p + size > b.length) break;
      if ([0xc0, 0xc1, 0xc2].includes(marker) && size >= 7) {
        height = v.getUint16(p + 3);
        width = v.getUint16(p + 5);
        break;
      }
      p += size;
    }
  }
  if (!type || !width || !height)
    throw new Error(
      'Choose a valid PNG/APNG, JPEG, WebP or GIF. SVG, AVIF, HEIC and video are not supported.'
    );
  if (width > 8192 || height > 8192 || width * height > 16000000)
    throw new Error('Input exceeds 8,192 pixels per side or 16 megapixels.');
  return { width, height, type, animated };
}

async function compress(file: File, s: CompressionSettings): Promise<CompressionResult> {
  validateSettings(s);
  if (!file.size || file.size > MAX_FILE)
    throw new Error('Each input must be non-empty and at most 20 MiB.');
  const data = await file.arrayBuffer(),
    header = inspect(data),
    notes: string[] = [];
  let decoder: Decoder | undefined, bitmap: ImageBitmap | undefined;
  try {
    const Decoder = decoderClass();
    let frameCount = 1;
    if (header.animated && s.animation) {
      if (!Decoder || !(await Decoder.isTypeSupported(header.type)))
        throw new Error(
          'Animated decoding needs a current Chrome or Edge browser over HTTPS (or localhost). You can also turn off Keep animation to export a still.'
        );
      decoder = new Decoder({ data, type: header.type, preferAnimation: true });
      await decoder.tracks.ready;
      frameCount = decoder.tracks.selectedTrack?.frameCount || 0;
      if (!frameCount) throw new Error('No decodable animation frames.');
      if (frameCount > 500 || frameCount * header.width * header.height > 120000000)
        throw new Error(
          'Animation exceeds 500 source frames or 120 million decoded pixels. Use a smaller source clip.'
        );
    } else {
      bitmap = await createImageBitmap(new Blob([data], { type: header.type }));
      // createImageBitmap applies EXIF orientation before fitting.
      header.width = bitmap.width;
      header.height = bitmap.height;
      if (header.animated) notes.push('Animation flattened to the first frame.');
    }
    const animated = frameCount > 1;
    let format = s.format;
    if (format === 'auto')
      format = animated
        ? s.preset === 'sticker'
          ? 'apng'
          : 'gif'
        : header.type === 'image/jpeg' &&
            !['emoji', 'sticker', 'avatar', 'banner'].includes(s.preset)
          ? 'jpeg'
          : 'png';
    if (animated && !['gif', 'apng'].includes(format))
      throw new Error(
        'Choose GIF or APNG to keep animation, or turn off Keep animation for a still.'
      );
    let width = s.width,
      height = s.height;
    if (s.fit === 'inside') {
      const scale = Math.min(1, width / header.width, height / header.height);
      width = Math.max(1, Math.round(header.width * scale));
      height = Math.max(1, Math.round(header.height * scale));
    }
    const canvas = new OffscreenCanvas(width, height),
      ctx = canvas.getContext('2d', { willReadFrequently: true })!;
    const draw = (image: CanvasImageSource) => {
      ctx.clearRect(0, 0, width, height);
      if (!s.transparent || format === 'jpeg') {
        ctx.fillStyle = s.background;
        ctx.fillRect(0, 0, width, height);
      }
      const scale = (s.fit === 'cover' ? Math.max : Math.min)(
        width / header.width,
        height / header.height
      );
      const w = header.width * scale,
        h = header.height * scale;
      ctx.imageSmoothingQuality = 'high';
      ctx.drawImage(image, (width - w) / 2, (height - h) / 2, w, h);
      return ctx.getImageData(0, 0, width, height).data;
    };
    let frames: Frame[] = [],
      time = 0,
      lastSample = -Infinity,
      decodedEnd = false;
    const start = animated ? s.start * 1000 : 0,
      end = start + s.duration * 1000;
    for (let i = 0; i < frameCount; i++) {
      report(`Reading frame ${i + 1} of ${frameCount}`);
      const image = decoder ? (await decoder.decode({ frameIndex: i })).image : bitmap!;
      try {
        const delay = decoder
          ? Math.max(
              20,
              (image as VideoFrame).duration ? (image as VideoFrame).duration! / 1000 : 100
            )
          : 100;
        const from = Math.max(start, time),
          to = Math.min(end, time + delay);
        if (to > from) {
          if (!frames.length || from - lastSample >= 1000 / s.fps - 1) {
            if ((frames.length + 1) * width * height > 32000000)
              throw new Error(
                'Output animation exceeds the 32-million-pixel working budget. Reduce dimensions, frame rate or clip length.'
              );
            frames.push({ pixels: draw(image), delay: to - from });
            lastSample = from;
          } else frames[frames.length - 1].delay += to - from;
        }
        time += delay;
        if (time >= end) {
          decodedEnd = i === frameCount - 1 && time === end;
          break;
        }
        decodedEnd = i === frameCount - 1;
      } finally {
        if (decoder) image.close();
      }
    }
    if (!frames.length) throw new Error('The clip start is past the end of this animation.');
    if (animated && (start > 0 || !decodedEnd))
      notes.push('Export contains only the selected clip.');
    if (animated && frames.length === 1)
      notes.push('The selected clip contains one frame; the export is a still.');
    const target = Math.floor(s.targetKB * 1024);
    let quality = s.quality,
      colors = s.colors;
    let best: CompressionResult | undefined;
    const encode = async () => {
      if (format === 'gif') return encodeGif(frames, width, height, colors, s.loop);
      if (format === 'png' || format === 'apng')
        return encodePng(frames, width, height, colors, s.loop);
      canvas.width = width;
      canvas.height = height;
      ctx.putImageData(new ImageData(new Uint8ClampedArray(frames[0].pixels), width, height), 0, 0);
      const blob = await canvas.convertToBlob({ type: `image/${format}`, quality: quality / 100 });
      if (blob.type !== `image/${format}`)
        throw new Error(`This browser cannot encode ${format.toUpperCase()}. Try PNG.`);
      return blob;
    };
    for (let attempt = 0; attempt < (s.autoFit ? 9 : 1); attempt++) {
      report(`Encoding${attempt ? ` · size pass ${attempt + 1}` : ''}`);
      const blob = await encode();
      if (blob.size > 20 * 1024 * 1024 && !s.autoFit)
        throw new Error('Output exceeds 20 MiB. Enable automatic fitting or reduce dimensions.');
      const passNotes = [...notes];
      if (attempt)
        passNotes.push('Automatic fitting reduced quality, colors, frames or dimensions.');
      if (format === 'gif' || (['png', 'apng'].includes(format) && colors < 256))
        passNotes.push(`${colors} color palette; partial transparency is reduced to on/off.`);
      if (format === 'jpeg')
        passNotes.push('JPEG uses the selected background in transparent areas.');
      const result = {
        blob,
        width,
        height,
        frames: frames.length,
        duration: animated ? frames.reduce((n, f) => n + f.delay, 0) / 1000 : 0,
        format: format === 'apng' && frames.length === 1 ? 'png' : format,
        target,
        fits: blob.size <= target,
        notes: passNotes
      };
      if (!best || blob.size < best.blob.size) best = result;
      if (result.fits) return result;
      if (['jpeg', 'webp'].includes(format) && quality > 35) quality = Math.max(35, quality - 15);
      else if (['gif', 'png', 'apng'].includes(format) && colors > 32) colors /= 2;
      else if (frames.length > 2) {
        frames = frames.filter((frame, i) => {
          if (i % 2) {
            frames[i - 1].delay += frame.delay;
            return false;
          }
          return true;
        });
      } else if (['custom', 'attachment'].includes(s.preset) && width > 32 && height > 32) {
        const oldWidth = width,
          oldHeight = height;
        width = Math.max(1, Math.round(width * 0.8));
        height = Math.max(1, Math.round(height * 0.8));
        const source = new OffscreenCanvas(oldWidth, oldHeight),
          context = source.getContext('2d')!;
        canvas.width = width;
        canvas.height = height;
        frames = frames.map((frame) => {
          context.putImageData(
            new ImageData(new Uint8ClampedArray(frame.pixels), oldWidth, oldHeight),
            0,
            0
          );
          ctx.clearRect(0, 0, width, height);
          ctx.drawImage(source, 0, 0, width, height);
          return { ...frame, pixels: ctx.getImageData(0, 0, width, height).data };
        });
      } else break;
    }
    if (!best || best.blob.size > MAX_FILE)
      throw new Error(
        'Could not produce an output under 20 MiB. Reduce dimensions or clip length.'
      );
    best.notes.push('Target not reached. Try a shorter clip, smaller dimensions or fewer colors.');
    return best;
  } finally {
    decoder?.close();
    bitmap?.close();
  }
}
self.onmessage = async ({ data }: MessageEvent<{ file: File; settings: CompressionSettings }>) => {
  try {
    self.postMessage({ result: await compress(data.file, data.settings) });
  } catch (error) {
    self.postMessage({
      error: error instanceof Error ? error.message : 'Could not compress this image.'
    });
  }
};
