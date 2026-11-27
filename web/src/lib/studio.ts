import { dimensions } from './editor';
import { api } from './types';

export type Region = {
  id: string;
  kind: 'blur' | 'pixelate' | 'motion' | 'solid';
  shape: 'rectangle' | 'ellipse';
  x: number;
  y: number;
  width: number;
  height: number;
  size: number;
  intensity: number;
  // Preserve both historical renderers; new regions separate size from amount.
  intensityMode?: 'strength' | 'blend';
  color: string;
};
export type Project = {
  version: 1;
  id: string;
  name: string;
  source: Blob;
  regions: Region[];
  updated: number;
};
export const MAX_SOURCE = 20 * 1024 * 1024;

function effectSize(size: number, intensity: number) {
  return Math.max(1, size * 8 * (intensity / 100) ** 2);
}

function pixelBlocks(
  ctx: CanvasRenderingContext2D,
  patch: HTMLCanvasElement,
  x: number,
  y: number,
  w: number,
  h: number
) {
  // Average every pixel in each block. Browser drawImage downsampling can use
  // different sampling on GPU and CPU canvases, exposing detail in exports.
  const source = ctx.getImageData(x, y, w, h).data;
  const pc = patch.getContext('2d')!;
  const output = pc.createImageData(patch.width, patch.height);
  for (let by = 0; by < patch.height; by++) {
    const top = Math.floor((by * h) / patch.height),
      bottom = Math.floor(((by + 1) * h) / patch.height);
    for (let bx = 0; bx < patch.width; bx++) {
      const left = Math.floor((bx * w) / patch.width),
        right = Math.floor(((bx + 1) * w) / patch.width);
      let red = 0,
        green = 0,
        blue = 0,
        alpha = 0;
      for (let py = top; py < bottom; py++) {
        for (let px = left; px < right; px++) {
          const i = (py * w + px) * 4,
            a = source[i + 3];
          red += source[i] * a;
          green += source[i + 1] * a;
          blue += source[i + 2] * a;
          alpha += a;
        }
      }
      const i = (by * patch.width + bx) * 4;
      if (alpha) {
        output.data[i] = Math.round(red / alpha);
        output.data[i + 1] = Math.round(green / alpha);
        output.data[i + 2] = Math.round(blue / alpha);
        output.data[i + 3] = Math.round(alpha / ((right - left) * (bottom - top)));
      }
    }
  }
  pc.putImageData(output, 0, 0);
}

// Work at a smaller resolution for large radii, keeping filtering bounded even
// on large images. Extend edge pixels so transparent filter padding cannot let
// the original show through around the image edges.
function strongBlur(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  radius: number,
  motion: boolean
) {
  const scale = Math.max(1, radius / 16);
  const pad = Math.ceil(radius * 3);
  const sx = Math.max(0, x - pad),
    sy = Math.max(0, y - pad);
  const sw = Math.min(ctx.canvas.width, x + w + pad) - sx;
  const sh = Math.min(ctx.canvas.height, y + h + pad) - sy;
  const pw = Math.max(1, Math.ceil(sw / scale));
  const ph = Math.max(1, Math.ceil(sh / scale));
  const border = Math.ceil(pad / scale) + 2;
  const patch = document.createElement('canvas');
  patch.width = pw + border * 2;
  patch.height = ph + border * 2;
  const pc = patch.getContext('2d', { willReadFrequently: true })!;
  const centre = document.createElement('canvas');
  centre.width = pw;
  centre.height = ph;
  if (pw === sw && ph === sh)
    centre.getContext('2d')!.putImageData(ctx.getImageData(sx, sy, sw, sh), 0, 0);
  else pixelBlocks(ctx, centre, sx, sy, sw, sh);
  // Nine slices cover the centre, sides and corners with clamped source pixels.
  const columns = [
    [0, pw, border, pw],
    [0, 1, 0, border],
    [pw - 1, 1, border + pw, border]
  ];
  const rows = [
    [0, ph, border, ph],
    [0, 1, 0, border],
    [ph - 1, 1, border + ph, border]
  ];
  for (const [ix, iw, ox, ow] of columns)
    for (const [iy, ih, oy, oh] of rows) pc.drawImage(centre, ix, iy, iw, ih, ox, oy, ow, oh);
  centre.width = 0;
  const filtered = document.createElement('canvas');
  filtered.width = patch.width;
  filtered.height = patch.height;
  const fc = filtered.getContext('2d', { willReadFrequently: true })!;
  if (motion) {
    // A dense sliding average avoids repeated translucent copies, which can
    // preserve readable ghosts and accumulate colour/alpha rounding errors.
    const reach = Math.max(1, Math.round((radius * pw) / sw)),
      samples = reach * 2 + 1;
    const source = pc.getImageData(0, 0, patch.width, patch.height).data;
    const output = fc.createImageData(patch.width, patch.height);
    for (let py = 0; py < patch.height; py++) {
      let red = 0,
        green = 0,
        blue = 0,
        alpha = 0;
      const add = (px: number, sign: number) => {
        const i = (py * patch.width + Math.max(0, Math.min(patch.width - 1, px))) * 4;
        const a = source[i + 3] * sign;
        red += source[i] * a;
        green += source[i + 1] * a;
        blue += source[i + 2] * a;
        alpha += a;
      };
      for (let px = -reach; px <= reach; px++) add(px, 1);
      for (let px = 0; px < patch.width; px++) {
        const i = (py * patch.width + px) * 4;
        if (alpha) {
          output.data[i] = Math.round(red / alpha);
          output.data[i + 1] = Math.round(green / alpha);
          output.data[i + 2] = Math.round(blue / alpha);
          output.data[i + 3] = Math.round(alpha / samples);
        }
        add(px - reach, -1);
        add(px + reach + 1, 1);
      }
    }
    fc.putImageData(output, 0, 0);
  } else {
    fc.filter = `blur(${radius / scale}px)`;
    fc.drawImage(patch, 0, 0);
  }
  ctx.clearRect(x, y, w, h);
  ctx.drawImage(filtered, border, border, pw, ph, sx, sy, sw, sh);
  patch.width = filtered.width = 0;
}

export async function decode(source: Blob): Promise<HTMLImageElement> {
  if (source.size > MAX_SOURCE) throw new Error('Choose an image smaller than 20 MB.');
  const url = URL.createObjectURL(source);
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    dimensions(image.naturalWidth, image.naturalHeight);
    // Freeze animations to one consistent frame for preview, project and export.
    const canvas = document.createElement('canvas');
    canvas.width = image.naturalWidth;
    canvas.height = image.naturalHeight;
    canvas.getContext('2d')!.drawImage(image, 0, 0);
    const still = new Image();
    still.src = canvas.toDataURL('image/png');
    await still.decode();
    return still;
  } finally {
    URL.revokeObjectURL(url);
  }
}

export function drawStudio(canvas: HTMLCanvasElement, image: HTMLImageElement, regions: Region[]) {
  // A reused display canvas can change its filter/clip rasterization after
  // readback in Chromium. Render new-mode projects on a fresh surface so the
  // same pixels are produced by slider updates, downloads and uploads.
  const target = canvas;
  if (regions.some((region) => region.intensityMode === 'blend'))
    canvas = document.createElement('canvas');
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  // Pixelation reads source pixels; use the same rasterization path in previews
  // and exports instead of switching after the first readback.
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(image, 0, 0);
  for (const r of regions) {
    const x = Math.max(0, Math.floor(r.x)),
      y = Math.max(0, Math.floor(r.y));
    const w = Math.min(canvas.width - x, Math.ceil(r.width)),
      h = Math.min(canvas.height - y, Math.ceil(r.height));
    if (w < 1 || h < 1) continue;
    const blend = r.intensityMode === 'blend';
    const original = blend && r.kind !== 'solid' ? ctx.getImageData(x, y, w, h) : null;
    ctx.save();
    ctx.beginPath();
    if (r.shape === 'ellipse') ctx.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
    else ctx.rect(x, y, w, h);
    ctx.clip();
    const strength = r.intensityMode === 'strength' || blend;
    const size = r.intensityMode === 'strength' ? effectSize(r.size, r.intensity) : r.size;
    ctx.globalAlpha = r.kind === 'solid' || strength ? 1 : r.intensity / 100;
    if (r.kind === 'solid') {
      ctx.fillStyle = r.color;
      ctx.fillRect(x, y, w, h);
    } else if (strength && (r.kind === 'blur' || r.kind === 'motion')) {
      strongBlur(ctx, x, y, w, h, size, r.kind === 'motion');
    } else {
      // Only allocate the selected region plus blur padding, not a full image per layer.
      const pad = Math.ceil(r.size * 3);
      const sx = Math.max(0, x - pad),
        sy = Math.max(0, y - pad);
      const sw = Math.min(canvas.width - sx, w + pad * 2),
        sh = Math.min(canvas.height - sy, h + pad * 2);
      const patch = document.createElement('canvas');
      if (r.kind === 'pixelate') {
        patch.width = Math.max(1, Math.ceil(w / size));
        patch.height = Math.max(1, Math.ceil(h / size));
        if (strength) pixelBlocks(ctx, patch, x, y, w, h);
        else patch.getContext('2d')!.drawImage(canvas, x, y, w, h, 0, 0, patch.width, patch.height);
        if (strength) ctx.clearRect(x, y, w, h);
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(patch, 0, 0, patch.width, patch.height, x, y, w, h);
      } else {
        patch.width = sw;
        patch.height = sh;
        patch.getContext('2d')!.drawImage(canvas, sx, sy, sw, sh, 0, 0, sw, sh);
        if (r.kind === 'blur') {
          ctx.filter = `blur(${r.size}px)`;
          ctx.drawImage(patch, sx, sy);
        } else {
          const streak = document.createElement('canvas');
          streak.width = sw;
          streak.height = sh;
          const sc = streak.getContext('2d')!;
          sc.globalCompositeOperation = 'lighter';
          sc.globalAlpha = 1 / 21;
          for (let i = -10; i <= 10; i++) sc.drawImage(patch, (i * r.size) / 10, 0);
          ctx.drawImage(streak, sx, sy);
          streak.width = 0;
        }
      }
      patch.width = 0;
    }
    ctx.restore();
    if (original && r.intensity < 100) {
      // Mix premultiplied pixels, not radii. This preserves the effect footprint
      // and transparent edges, and works identically for previews and exports.
      const result = ctx.getImageData(x, y, w, h);
      const amount = r.intensity / 100;
      for (let i = 0; i < result.data.length; i += 4) {
        const before = original.data[i + 3] * (1 - amount);
        const after = result.data[i + 3] * amount;
        const alpha = before + after;
        for (let channel = 0; channel < 3; channel++)
          result.data[i + channel] = alpha
            ? Math.round(
                (original.data[i + channel] * before + result.data[i + channel] * after) / alpha
              )
            : 0;
        result.data[i + 3] = Math.round(alpha);
      }
      ctx.putImageData(result, x, y);
    }
  }
  if (canvas !== target) {
    target.width = canvas.width;
    target.height = canvas.height;
    target.getContext('2d', { willReadFrequently: true })!.drawImage(canvas, 0, 0);
    canvas.width = 0;
  }
}

export function canvasBlob(canvas: HTMLCanvasElement, format = 'png', quality = 90): Promise<Blob> {
  const mime = format === 'jpg' ? 'image/jpeg' : `image/${format}`;
  return new Promise((resolve, reject) =>
    canvas.toBlob(
      (blob) => {
        if (!blob || blob.type !== mime)
          reject(new Error('This browser cannot export that format. Choose PNG.'));
        else resolve(blob);
      },
      mime,
      quality / 100
    )
  );
}
export function downloadBlob(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob),
    a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

async function database() {
  return new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open('luma-image-studio', 1);
    request.onupgradeneeded = () =>
      request.result.createObjectStore('projects', { keyPath: 'key' });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () =>
      reject(new Error('Browser storage is unavailable. Download a project backup instead.'));
  });
}
export async function projectStore(
  owner: string,
  action: 'list' | 'save' | 'delete',
  value?: Project | string
): Promise<Project[]> {
  const db = await database();
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction('projects', action === 'list' ? 'readonly' : 'readwrite');
      const store = tx.objectStore('projects');
      let records: (Project & { owner: string })[] = [];
      if (action === 'save')
        store.put({ ...(value as Project), owner, key: `${owner}:${(value as Project).id}` });
      else if (action === 'delete') store.delete(`${owner}:${value}`);
      else {
        const request = store.getAll();
        request.onsuccess = () => {
          records = request.result;
        };
      }
      tx.oncomplete = () =>
        resolve(records.filter((r) => r.owner === owner).sort((a, b) => b.updated - a.updated));
      tx.onerror = () =>
        reject(new Error('Project could not be saved in this browser. Download a project backup.'));
      tx.onabort = tx.onerror;
    });
  } finally {
    db.close();
  }
}
export async function exportProject(project: Project) {
  const source = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = reject;
    reader.readAsDataURL(project.source);
  });
  downloadBlob(
    new Blob([JSON.stringify({ ...project, source })], { type: 'application/json' }),
    `${project.name}.luma.json`
  );
}
export async function importProject(file: File): Promise<Project> {
  if (file.size > 60 * 1024 * 1024) throw new Error('Project files must be smaller than 60 MB.');
  const p = JSON.parse(await file.text());
  if (
    !p ||
    p.version !== 1 ||
    typeof p.name !== 'string' ||
    p.name.length > 200 ||
    typeof p.source !== 'string' ||
    !/^data:image\/png;base64,/.test(p.source) ||
    !Array.isArray(p.regions) ||
    p.regions.length > 100
  )
    throw new Error('This is not a supported Luma project.');
  for (const r of p.regions) {
    if (
      !r ||
      !['blur', 'pixelate', 'motion', 'solid'].includes(r.kind) ||
      !['rectangle', 'ellipse'].includes(r.shape) ||
      (r.intensityMode !== undefined &&
        r.intensityMode !== 'strength' &&
        r.intensityMode !== 'blend') ||
      typeof r.id !== 'string' ||
      !/^#[0-9a-f]{6}$/i.test(r.color) ||
      !['x', 'y', 'width', 'height', 'size', 'intensity'].every((k) => Number.isFinite(r[k])) ||
      r.x < 0 ||
      r.y < 0 ||
      r.width < 1 ||
      r.height < 1 ||
      r.x + r.width > 8192 ||
      r.y + r.height > 8192 ||
      r.size < 1 ||
      r.size > (r.intensityMode === 'blend' ? 800 : 100) ||
      r.intensity < 1 ||
      r.intensity > 100
    )
      throw new Error('The project contains an invalid region.');
  }
  if (new Set(p.regions.map((r: Region) => r.id)).size !== p.regions.length)
    throw new Error('The project contains duplicate regions.');
  // Decode locally: data-URL fetches are intentionally blocked by Luma's connect-src CSP.
  const encoded = p.source.slice(p.source.indexOf(',') + 1);
  if (encoded.length > Math.ceil(MAX_SOURCE / 3) * 4)
    throw new Error('Project image exceeds 20 MB.');
  const source = new Blob([Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0))], {
    type: 'image/png'
  });
  return {
    version: 1,
    id: crypto.randomUUID(),
    name: p.name,
    source,
    regions: p.regions,
    updated: Date.now()
  };
}

export async function uploadStudio(
  blob: Blob,
  name: string,
  format: string,
  visibility: string,
  progress: (n: number) => void
) {
  let session: string | undefined;
  try {
    session = (
      await api<{ id: string }>('/uploads', 'POST', {
        filename: `${name}.${format}`,
        size: blob.size,
        options: {
          visibility,
          format,
          duplicates: 'keep',
          retain_metadata: false,
          use_folder_defaults: false
        }
      })
    ).id;
    for (let offset = 0; offset < blob.size; offset += 1048576) {
      const response = await fetch(`/api/v1/uploads/${session}`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/octet-stream', 'Upload-Offset': String(offset) },
        body: blob.slice(offset, offset + 1048576)
      });
      if (!response.ok)
        throw new Error(
          (await response.json().catch(() => ({}))).error || 'Upload interrupted. Please try again.'
        );
      progress(Math.min(95, Math.round(((offset + 1048576) / blob.size) * 95)));
    }
    const result = await api<{ url: string; id: string }>(`/uploads/${session}/complete`, 'POST');
    session = undefined;
    progress(100);
    return result;
  } finally {
    if (session) await api(`/uploads/${session}`, 'DELETE').catch(() => {});
  }
}
