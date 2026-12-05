import {
  MAX_FILE,
  validateSettings,
  type CompressionSettings,
  type CompressionResult
} from './compression';
import type { Frame } from './compression-codecs';

export const isVideo = (file: File) => /\.(mp4|m4v|webm)$/i.test(file.name);

export async function convertVideo(
  file: File,
  settings: CompressionSettings,
  signal: AbortSignal,
  progress: (message: string) => void
): Promise<CompressionResult> {
  validateSettings(settings);
  if (!file.size || file.size > MAX_FILE)
    throw new Error('Video inputs must be nonempty and at most 20 MiB.');
  const header = new Uint8Array(await file.slice(0, 16).arrayBuffer());
  const mp4 = String.fromCharCode(...header.slice(4, 8)) === 'ftyp';
  const webm = header[0] === 0x1a && header[1] === 0x45 && header[2] === 0xdf && header[3] === 0xa3;
  if (!mp4 && !webm)
    throw new Error('Choose an MP4/M4V or WebM video with a matching container signature.');
  const video = document.createElement('video');
  video.muted = true;
  video.playsInline = true;
  video.preload = 'auto';
  const url = URL.createObjectURL(file);
  const local = new AbortController();
  const abort = () => local.abort();
  signal.addEventListener('abort', abort, { once: true });
  if (signal.aborted) local.abort();
  const timer = setTimeout(abort, 90000);
  let worker: Worker | undefined;
  const wait = (event: string, action: () => void) =>
    new Promise<void>((resolve, reject) => {
      const cleanup = () => {
        video.removeEventListener(event, done);
        video.removeEventListener('error', fail);
        local.signal.removeEventListener('abort', cancelled);
      };
      const done = () => {
        cleanup();
        resolve();
      };
      const fail = () => {
        cleanup();
        reject(
          new Error('This browser cannot decode this video. Try an H.264 MP4 or VP8/VP9 WebM.')
        );
      };
      const cancelled = () => {
        cleanup();
        reject(
          new Error(
            signal.aborted
              ? 'Cancelled.'
              : 'Video processing exceeded 90 seconds. Choose a shorter or smaller clip.'
          )
        );
      };
      video.addEventListener(event, done, { once: true });
      video.addEventListener('error', fail, { once: true });
      local.signal.addEventListener('abort', cancelled, { once: true });
      if (local.signal.aborted) cancelled();
      else action();
    });
  try {
    progress('Reading video metadata');
    await wait('loadeddata', () => {
      video.src = url;
      video.load();
    });
    if (!Number.isFinite(video.duration) || video.duration <= 0)
      throw new Error('The video needs a finite, seekable duration.');
    if (
      !video.videoWidth ||
      video.videoWidth > 8192 ||
      video.videoHeight > 8192 ||
      video.videoWidth * video.videoHeight > 16000000
    )
      throw new Error('Video frames must be at most 16 megapixels and 8192 pixels per side.');
    if (settings.start >= video.duration)
      throw new Error('Clip start is past the end of the video.');
    const duration = Math.min(settings.duration, video.duration - settings.start);
    const count = settings.animation ? Math.ceil(duration * settings.fps) : 1;
    if (count > 500 || count * video.videoWidth * video.videoHeight > 120000000)
      throw new Error(
        'Clip exceeds the 500-frame / 120-million-source-pixel budget. Reduce FPS or duration.'
      );
    let width = settings.width,
      height = settings.height;
    if (settings.fit === 'inside') {
      const scale = Math.min(1, width / video.videoWidth, height / video.videoHeight);
      width = Math.max(1, Math.round(video.videoWidth * scale));
      height = Math.max(1, Math.round(video.videoHeight * scale));
    }
    if (count * width * height > 32000000)
      throw new Error(
        'Clip exceeds the 32-million-output-pixel budget. Reduce dimensions, FPS or duration.'
      );
    const format =
      settings.format === 'auto'
        ? settings.animation
          ? settings.preset === 'sticker'
            ? 'apng'
            : 'gif'
          : 'png'
        : settings.format;
    if (settings.animation && !['gif', 'apng'].includes(format))
      throw new Error(
        'Choose GIF/APNG for a video clip, or disable Keep animation to capture a still.'
      );
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
    const frames: Frame[] = [];
    for (let i = 0; i < count; i++) {
      if (local.signal.aborted) throw new Error('Video processing cancelled or timed out.');
      const time = settings.start + i / settings.fps;
      if (Math.abs(video.currentTime - time) > 0.000001)
        await wait('seeked', () => {
          video.currentTime = time;
        });
      ctx.clearRect(0, 0, width, height);
      if (!settings.transparent || format === 'jpeg') {
        ctx.fillStyle = settings.background;
        ctx.fillRect(0, 0, width, height);
      }
      const scale = (settings.fit === 'cover' ? Math.max : Math.min)(
        width / video.videoWidth,
        height / video.videoHeight
      );
      const w = video.videoWidth * scale,
        h = video.videoHeight * scale;
      ctx.drawImage(video, (width - w) / 2, (height - h) / 2, w, h);
      frames.push({
        pixels: ctx.getImageData(0, 0, width, height).data,
        delay: Math.max(1, Math.min(1 / settings.fps, duration - i / settings.fps) * 1000)
      });
      progress(`Captured frame ${i + 1} of ${count}`);
    }
    return await new Promise<CompressionResult>((resolve, reject) => {
      worker = new Worker(new URL('./video.worker.ts', import.meta.url), { type: 'module' });
      const cancelled = () => {
        worker?.terminate();
        reject(new Error('Video processing cancelled or timed out.'));
      };
      local.signal.addEventListener('abort', cancelled, { once: true });
      worker.onmessage = ({ data }) => {
        if (data.progress) {
          progress(data.progress);
          return;
        }
        local.signal.removeEventListener('abort', cancelled);
        if (data.error) reject(new Error(data.error));
        else resolve(data.result);
      };
      worker.onerror = () => {
        local.signal.removeEventListener('abort', cancelled);
        reject(new Error('Video encoder stopped. Try smaller dimensions.'));
      };
      if (local.signal.aborted) {
        cancelled();
        return;
      }
      worker.postMessage(
        { frames, width, height, format, settings },
        frames.map((f) => f.pixels.buffer)
      );
    });
  } finally {
    clearTimeout(timer);
    signal.removeEventListener('abort', abort);
    worker?.terminate();
    video.removeAttribute('src');
    video.load();
    URL.revokeObjectURL(url);
  }
}
