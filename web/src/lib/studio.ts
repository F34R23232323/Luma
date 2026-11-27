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
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const ctx = canvas.getContext('2d')!;
  ctx.drawImage(image, 0, 0);
  for (const r of regions) {
    const x = Math.max(0, Math.floor(r.x)),
      y = Math.max(0, Math.floor(r.y));
    const w = Math.min(canvas.width - x, Math.ceil(r.width)),
      h = Math.min(canvas.height - y, Math.ceil(r.height));
    if (w < 1 || h < 1) continue;
    ctx.save();
    ctx.beginPath();
    if (r.shape === 'ellipse') ctx.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
    else ctx.rect(x, y, w, h);
    ctx.clip();
    ctx.globalAlpha = r.kind === 'solid' ? 1 : r.intensity / 100;
    if (r.kind === 'solid') {
      ctx.fillStyle = r.color;
      ctx.fillRect(x, y, w, h);
    } else {
      // Only allocate the selected region plus blur padding, not a full image per layer.
      const pad = Math.ceil(r.size * 3);
      const sx = Math.max(0, x - pad),
        sy = Math.max(0, y - pad);
      const sw = Math.min(canvas.width - sx, w + pad * 2),
        sh = Math.min(canvas.height - sy, h + pad * 2);
      const patch = document.createElement('canvas');
      if (r.kind === 'pixelate') {
        patch.width = Math.max(1, Math.ceil(w / r.size));
        patch.height = Math.max(1, Math.ceil(h / r.size));
        patch.getContext('2d')!.drawImage(canvas, x, y, w, h, 0, 0, patch.width, patch.height);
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
      r.size > 100 ||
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
