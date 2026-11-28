export type OutputFormat = 'auto' | 'jpeg' | 'png' | 'webp' | 'gif' | 'apng';
export type CompressionSettings = {
  preset: string;
  format: OutputFormat;
  width: number;
  height: number;
  fit: 'contain' | 'cover' | 'inside';
  quality: number;
  targetKB: number;
  autoFit: boolean;
  colors: number;
  fps: number;
  start: number;
  duration: number;
  animation: boolean;
  loop: boolean;
  transparent: boolean;
  background: string;
};
export type CompressionResult = {
  blob: Blob;
  width: number;
  height: number;
  frames: number;
  duration: number;
  format: string;
  target: number;
  fits: boolean;
  notes: string[];
};
type Preset = {
  id: string;
  name: string;
  icon: string;
  summary: string;
  detail: string;
  source?: string;
  settings: Partial<CompressionSettings>;
};
export const presets: Preset[] = [
  {
    id: 'custom',
    name: 'Custom',
    icon: 'sliders',
    summary: 'Your own settings',
    detail:
      'Resize and compress for any destination. A size target is best effort; every result is measured.',
    settings: {}
  },
  {
    id: 'emoji',
    name: 'Discord emoji',
    icon: 'circle',
    summary: '128 × 128 · under 256 KB',
    detail:
      '128 × 128 is Discord’s recommended size. Exports PNG for stills or GIF for animation, with a small size margin.',
    source: 'https://discord.com/blog/beginners-guide-to-custom-emojis',
    settings: { width: 128, height: 128, fit: 'contain', targetKB: 249 }
  },
  {
    id: 'sticker',
    name: 'Discord sticker',
    icon: 'image',
    summary: '320 × 320 · up to 512 KB',
    detail:
      'Exact 320 × 320 canvas. PNG for stills, APNG for animation. The five-second clip is a conservative preset; choose its start below.',
    source:
      'https://support.discord.com/hc/en-us/articles/4402687377815-Tips-for-Sticker-Creators-FAQ',
    settings: { width: 320, height: 320, fit: 'contain', targetKB: 500, duration: 5, fps: 15 }
  },
  {
    id: 'avatar',
    name: 'Discord avatar',
    icon: 'circle',
    summary: '512 × 512 · 8 MB target',
    detail:
      'A conservative 8 MB target, based on Discord’s server-avatar FAQ; 512 × 512 is a Luma working size, not a required size. Animated avatars need Nitro.',
    source: 'https://support.discord.com/hc/en-us/articles/4409388345495-Per-Server-Profiles',
    settings: { width: 512, height: 512, fit: 'cover', targetKB: 7800 }
  },
  {
    id: 'banner',
    name: 'Profile banner',
    icon: 'image',
    summary: '680 × 240 · under 10 MB',
    detail:
      'Discord specifies at least 680 × 240 and PNG, JPG or animated GIF under 10 MB. Image and animated banners require Nitro.',
    source: 'https://support.discord.com/hc/en-us/articles/4403147417623-Custom-Profiles',
    settings: { width: 680, height: 240, fit: 'cover', targetKB: 9700 }
  },
  {
    id: 'attachment',
    name: 'Discord attachment',
    icon: 'link',
    summary: 'Free accounts · 20 MB',
    detail:
      'Discord’s current FAQ lists 20 MB free, 50 MB Nitro Basic and up to 1 GB Nitro, with experiments possible. Luma accepts up to 20 MiB per input; use Custom for a smaller target.',
    source: 'https://support.discord.com/hc/en-us/articles/25444343291031-File-Attachments-FAQ',
    settings: { targetKB: 19500 }
  }
];
export function settingsFor(id: string): CompressionSettings {
  return {
    preset: id,
    format: 'auto',
    width: 1600,
    height: 1600,
    fit: 'inside',
    quality: 82,
    targetKB: 1024,
    autoFit: true,
    colors: 256,
    fps: 20,
    start: 0,
    duration: 15,
    animation: true,
    loop: true,
    transparent: true,
    background: '#ffffff',
    ...presets.find((p) => p.id === id)?.settings
  };
}
export function validateSettings(s: CompressionSettings) {
  const range = (v: number, min: number, max: number) => Number.isFinite(v) && v >= min && v <= max;
  if (
    ![s.width, s.height].every((v) => Number.isInteger(v) && range(v, 1, 4096)) ||
    s.width * s.height > 16000000
  )
    throw new Error('Output dimensions must be 1–4,096 pixels and at most 16 megapixels.');
  if (
    !range(s.targetKB, 1, 20480) ||
    !range(s.quality, 10, 100) ||
    !range(s.fps, 1, 50) ||
    !range(s.start, 0, 600) ||
    !range(s.duration, 0.1, 30) ||
    ![16, 32, 64, 128, 256].includes(s.colors)
  )
    throw new Error('Check the size target, quality, palette, frame rate and clip settings.');
  if (!/^#[a-f\d]{6}$/i.test(s.background)) throw new Error('Choose a valid background color.');
}
export const MAX_FILE = 20 * 1024 * 1024;
export const MAX_BATCH = 200 * 1024 * 1024;
export function outputName(name: string, format: string, index?: number) {
  const stem =
    name
      .replace(/\.[^.]*$/, '')
      .replace(/[^a-zA-Z0-9_-]/g, '_')
      .slice(0, 80) || 'image';
  return `${index === undefined ? '' : `${index + 1}-`}${stem}-compressed.${format === 'jpeg' ? 'jpg' : format === 'apng' ? 'png' : format}`;
}

export function compressFile(
  file: File,
  settings: CompressionSettings,
  signal: AbortSignal,
  progress: (message: string) => void
): Promise<CompressionResult> {
  return new Promise((resolve, reject) => {
    if (signal.aborted) return reject(new DOMException('Cancelled', 'AbortError'));
    const worker = new Worker(new URL('./compression.worker.ts', import.meta.url), {
      type: 'module'
    });
    const finish = () => {
      clearTimeout(timer);
      signal.removeEventListener('abort', abort);
      worker.terminate();
    };
    const abort = () => {
      finish();
      reject(new DOMException('Cancelled', 'AbortError'));
    };
    const timer = setTimeout(() => {
      finish();
      reject(
        new Error('Processing exceeded 90 seconds. Try a shorter clip or smaller dimensions.')
      );
    }, 90000);
    signal.addEventListener('abort', abort, { once: true });
    worker.onmessage = ({ data }) => {
      if (data.progress) return progress(data.progress);
      finish();
      if (data.error) reject(new Error(data.error));
      else resolve(data.result);
    };
    worker.onerror = () => {
      finish();
      reject(
        new Error(
          'The image processor stopped. Try a smaller image or a current Chrome/Edge browser.'
        )
      );
    };
    worker.postMessage({ file, settings });
  });
}
