import {
  MAX_FILE,
  validateSettings,
  type CompressionSettings,
  type CompressionResult
} from './compression';
import type { Frame } from './compression-codecs';

export const isVideo = (file: File) => /\.(mp4|m4v|webm)$/i.test(file.name);

export class GifSizeError extends Error {
  constructor(readonly suggestedEdge: number) {
    super('This GIF exceeds 20 MiB. Try a smaller size or trim the clip.');
  }
}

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
  const abort = () => local.abort(new Error('Video conversion cancelled.'));
  signal.addEventListener('abort', abort, { once: true });
  if (signal.aborted) abort();
  const timer = setTimeout(
    () =>
      local.abort(
        new Error(
          'Video conversion reached the 90-second limit. Try a shorter clip or the Fast preset.'
        )
      ),
    90000
  );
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
        reject(local.signal.reason);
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
    let width = settings.width,
      height = settings.height;
    if (settings.fit === 'inside') {
      const scale = Math.min(1, width / video.videoWidth, height / video.videoHeight);
      width = Math.max(1, Math.round(video.videoWidth * scale));
      height = Math.max(1, Math.round(video.videoHeight * scale));
    }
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
    const seek = async (time: number) => {
      local.signal.throwIfAborted();
      if (Math.abs(video.currentTime - time) > 0.000001)
        await wait('seeked', () => {
          video.currentTime = time;
        });
    };
    const buffered = Math.min(
      500,
      Math.floor(120000000 / (video.videoWidth * video.videoHeight)),
      Math.floor(32000000 / (width * height))
    );
    if (
      format === 'gif' &&
      settings.animation &&
      settings.fit === 'inside' &&
      (!settings.autoFit || count > buffered)
    ) {
      const maxFrames = Math.floor(6000000000 / (video.videoWidth * video.videoHeight));
      const gifFrames = Math.max(1, Math.round(duration * settings.fps));
      if (gifFrames > maxFrames)
        throw new Error(
          `At this resolution, trim to ${Math.floor((maxFrames * 10) / settings.fps) / 10}s or choose a lower frame rate.`
        );
      worker = new Worker(new URL('./video-gif.worker.ts', import.meta.url), { type: 'module' });
      return await streamGif(
        worker,
        video,
        mp4 && typeof VideoDecoder !== 'undefined' ? file : undefined,
        seek,
        settings,
        width,
        height,
        gifFrames,
        duration,
        local.signal,
        progress
      );
    }
    if (count > buffered)
      throw new Error(
        `For this export, trim to ${Math.floor((buffered * 10) / settings.fps) / 10}s or use the GIF editor for longer clips.`
      );
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
    const frames: Frame[] = [];
    for (let i = 0; i < count; i++) {
      await seek(settings.start + i / settings.fps);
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
        reject(local.signal.reason);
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

async function streamGif(
  worker: Worker,
  video: HTMLVideoElement,
  mp4: File | undefined,
  seek: (time: number) => Promise<void>,
  settings: CompressionSettings,
  width: number,
  height: number,
  count: number,
  duration: number,
  signal: AbortSignal,
  progress: (message: string) => void
): Promise<CompressionResult> {
  type Reply = {
    blob?: Blob;
    duration?: number;
    error?: string;
    tooLarge?: number;
    progress?: number;
    resumeAt?: number;
  };
  const report = (frame: number) => progress(`Creating GIF · frame ${frame} of ${count}`);
  const send = (message: object, transfer: Transferable[]) =>
    new Promise<Reply>((resolve, reject) => {
      const cancel = () => reject(signal.reason);
      if (signal.aborted) return cancel();
      signal.addEventListener('abort', cancel, { once: true });
      worker.onmessage = ({ data }: MessageEvent<Reply>) => {
        if (data.progress) {
          report(data.progress);
          return;
        }
        signal.removeEventListener('abort', cancel);
        if (data.error) reject(new Error(data.error));
        else if (data.tooLarge) {
          const ratio = 0.85 * Math.sqrt(data.tooLarge / count);
          reject(new GifSizeError(Math.max(1, Math.floor(Math.max(width, height) * ratio))));
        } else resolve(data);
      };
      worker.onerror = () => {
        signal.removeEventListener('abort', cancel);
        reject(new Error('The GIF encoder stopped. Try a smaller preset.'));
      };
      worker.postMessage(message, transfer);
    });
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d', { alpha: false, willReadFrequently: true })!;
  // Sample just inside the frame to avoid rounding to the previous timestamp.
  const timestamps = Array.from({ length: count }, (_, frame) => {
    const offset = frame / settings.fps;
    return settings.start + offset + Math.min(0.001, (duration - offset) / 2);
  });
  const capture = async (frame: number) => {
    await seek(timestamps[frame]);
    ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
    return ctx.getImageData(0, 0, canvas.width, canvas.height).data;
  };
  progress('Sampling colors across the clip…');
  const scale = Math.min(1, 180 / Math.max(width, height));
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  ctx.imageSmoothingEnabled = false;
  const samples: Frame[] = [];
  const n = Math.min(count, 7);
  for (let i = 0; i < n; i++)
    samples.push({
      pixels: await capture(Math.round((i * (count - 1)) / Math.max(1, n - 1))),
      delay: 0
    });
  let result = await send(
    {
      samples,
      width,
      height,
      colors: settings.colors,
      loop: settings.loop && count > 1,
      clip: mp4 && {
        file: mp4,
        timestamps,
        duration,
        fps: settings.fps,
        sourceWidth: video.videoWidth,
        sourceHeight: video.videoHeight
      }
    },
    samples.map((s) => s.pixels.buffer)
  );
  // The decoder can be unavailable or fail partway through a clip. Keep the
  // encoded prefix and send at most one fallback RGBA frame at a time.
  if (result.resumeAt !== undefined) {
    canvas.width = width;
    canvas.height = height;
    for (let i = result.resumeAt; i < count; i++) {
      report(i + 1);
      const pixels = await capture(i);
      const last = i + 1 === count;
      result = await send({ pixels, until: last ? duration : (i + 1) / settings.fps, last }, [
        pixels.buffer
      ]);
    }
  }
  if (!result.blob || !result.duration) throw new Error('Could not finish the GIF.');
  const target = settings.targetKB * 1024;
  const fits = result.blob.size <= target;
  return {
    blob: result.blob,
    width,
    height,
    frames: count,
    duration: result.duration,
    format: 'gif',
    target,
    fits,
    notes: [
      'Video exported without audio.',
      ...(!fits ? ['Target not reached. Try a shorter clip or smaller dimensions.'] : [])
    ]
  };
}
