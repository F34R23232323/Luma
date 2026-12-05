import { encodeGif, encodePng, type Frame } from './compression-codecs';
import { MAX_FILE, type CompressionSettings, type CompressionResult } from './compression';
self.onmessage = async ({
  data
}: MessageEvent<{
  frames: Frame[];
  width: number;
  height: number;
  format: string;
  settings: CompressionSettings;
}>) => {
  try {
    let { frames } = data;
    const { width, height, format, settings: s } = data;
    let colors = s.colors,
      best: CompressionResult | undefined;
    for (let pass = 0; pass < (s.autoFit ? 8 : 1); pass++) {
      self.postMessage({
        progress: `Encoding ${format.toUpperCase()}${pass ? ` · fitting pass ${pass + 1}` : ''}`
      });
      let blob: Blob;
      if (format === 'gif') blob = encodeGif(frames, width, height, colors, s.loop);
      else if (['png', 'apng'].includes(format))
        blob = await encodePng(frames, width, height, colors, s.loop);
      else {
        const canvas = new OffscreenCanvas(width, height);
        canvas
          .getContext('2d')!
          .putImageData(
            new ImageData(new Uint8ClampedArray(frames[0].pixels), width, height),
            0,
            0
          );
        blob = await canvas.convertToBlob({ type: `image/${format}`, quality: s.quality / 100 });
        if (blob.type !== `image/${format}`)
          throw new Error('This browser does not support the selected output encoder.');
      }
      const result: CompressionResult = {
        blob,
        width,
        height,
        frames: frames.length,
        duration: s.animation ? frames.reduce((n, f) => n + f.delay, 0) / 1000 : 0,
        format,
        target: s.targetKB * 1024,
        fits: blob.size <= s.targetKB * 1024,
        notes: [
          'Exported from the selected video clip. Audio is not included.',
          ...(pass ? ['Automatic fitting reduced palette or frame rate.'] : [])
        ]
      };
      if (!best || blob.size < best.blob.size) best = result;
      if (result.fits) break;
      if (colors > 32) colors /= 2;
      else if (frames.length > 2)
        frames = frames.filter((f, i) => {
          if (i % 2) {
            frames[i - 1].delay += f.delay;
            return false;
          }
          return true;
        });
      else break;
    }
    if (!best || best.blob.size > MAX_FILE)
      throw new Error('Output exceeds 20 MiB. Reduce dimensions or duration.');
    if (!best.fits)
      best.notes.push('Target not reached. Try smaller dimensions or a shorter clip.');
    self.postMessage({ result: best });
  } catch (e) {
    self.postMessage({ error: (e as Error).message });
  }
};
