export interface User {
  id: string;
  name: string;
  email: string;
  role: string;
  quota: number;
  settings: Record<string, unknown>;
  permissions: string[];
  avatar_image?: string | null;
}
export interface Media {
  id: string;
  custom_slug?: string | null;
  title: string;
  filename: string;
  description: string;
  extension: string;
  mime: string;
  size: number;
  width: number;
  height: number;
  folder_id: string | null;
  visibility: string;
  favorite: boolean;
  tags: string[];
  source: string;
  frames: number;
  sha256: string;
  original_filename: string;
  rating: number;
  pinned: boolean;
  palette: number[];
  metadata: {
    alpha_channel?: boolean;
    color_profile?: string;
    palette?: string[];
    perceptual_hash?: string;
    exif?: Record<string, string>;
  };
  views: number;
  downloads: number;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
  expires_at: string | null;
  moderation_blocked?: boolean;
  comments_enabled?: boolean;
  explore?: boolean;
}
export interface Folder {
  id: string;
  name: string;
  parent_id: string | null;
  color: string;
  count: number;
  size: number;
  description?: string;
  icon?: string;
  cover_image?: string | null;
  pinned?: boolean;
  favorite?: boolean;
  defaults?: Record<string, unknown>;
  retention_days?: number | null;
}
export interface Collection {
  id: string;
  name: string;
  description: string;
  count: number;
  cover: string | null;
  rules?: Record<string, unknown> | null;
  cover_image?: string | null;
  pinned?: boolean;
}
export interface RoutingRule {
  kind: string;
  pattern: string;
  key: string;
  folder_id: string | null;
  subpath: string;
}
export interface ProfileOptions {
  video_gif?: 'fast' | 'balanced' | 'detail' | 'disabled';
  upload?: {
    filename_pattern?: string;
    format?: string;
    quality?: number;
    duplicates?: string;
    retain_metadata?: boolean;
    use_folder_defaults?: boolean;
  };
  rules?: RoutingRule[];
  metadata?: Record<string, string>;
  url_kind?: string;
  domain_id?: string | null;
}
export interface Profile {
  id: string;
  name: string;
  folder_id: string | null;
  collection_id: string | null;
  visibility: string;
  tags: string[];
  date_routing: string;
  expires_hours: number | null;
  max_size: number;
  revoked_at: string | null;
  last_used_at: string | null;
  upload_count: number;
  created_at: string;
  options?: ProfileOptions;
}
export interface Share {
  alias?: string;
  password_protected?: boolean;
  allowed_users?: string[];
  views?: number;
  downloads?: number;
  max_views?: number | null;
  max_downloads?: number | null;
  allow_original?: boolean;
  allow_transform?: boolean;
  show_metadata?: boolean;
  show_description?: boolean;
  id: string;
  image_id: string;
  label: string;
  title: string;
  extension: string;
  visibility: string;
  expires_at: string | null;
  revoked_at: string | null;
  created_at: string;
}
export interface Stats {
  summary: {
    images: number;
    storage: number;
    favorites: number;
    trash: number;
    requests: number;
    downloads: number;
    today: number;
    week: number;
    month: number;
  };
  quota: number;
  bandwidth: number;
  history: { date: string; uploads: number; requests: number; bandwidth: number }[];
  formats: { format: string; size: number; count: number }[];
  sources: { source: string; count: number }[];
  activity: {
    id: number;
    kind: string;
    detail: string;
    image_id: string | null;
    created_at: string;
  }[];
}
export type Page =
  | 'files'
  | 'compressor'
  | 'editor'
  | 'requests'
  | 'dashboard'
  | 'library'
  | 'favorites'
  | 'folders'
  | 'collections'
  | 'shares'
  | 'sharex'
  | 'analytics'
  | 'integrations'
  | 'trash'
  | 'settings'
  | 'admin';
export const bytes = (n: number) => {
  if (n === 0) return '0 B';
  const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), 4);
  return `${(n / 1024 ** i).toFixed(i === 0 ? 0 : i === 1 ? 0 : 1)} ${['B', 'KB', 'MB', 'GB', 'TB'][i]}`;
};
export const date = (v: string) =>
  new Date(v).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' });
export const relative = (v: string) => {
  const s = (Date.now() - new Date(v).getTime()) / 1000;
  return s < 60
    ? 'Just now'
    : s < 3600
      ? `${Math.floor(s / 60)}m ago`
      : s < 86400
        ? `${Math.floor(s / 3600)}h ago`
        : date(v);
};
export const direct = (m: Pick<Media, 'id' | 'extension' | 'custom_slug'>, format = m.extension) =>
  `/i/${m.custom_slug || m.id}.${format}`;
// Imports and database edits can change the canonical URL after the gallery was loaded.
// Only refresh the slug, leaving in-progress image edits untouched.
export async function refreshImageSlug(image: Media) {
  const current = await api<Media>(`/images/${image.id}`, 'GET', undefined, { cache: 'no-store' });
  if (!Object.hasOwn(current, 'custom_slug')) {
    throw new Error(
      'The API is missing custom image URLs. Rebuild and restart the API with the current source.'
    );
  }
  image.custom_slug = current.custom_slug;
}
export const thumb = (m: Pick<Media, 'id'> & { deleted_at?: string | null }) =>
  m.deleted_at ? `/api/v1/images/${m.id}/preview` : `/t/${m.id}.webp`;
export async function api<T = Record<string, unknown>>(
  path: string,
  method = 'GET',
  body?: unknown,
  options: Pick<RequestInit, 'cache'> = {}
): Promise<T> {
  const response = await fetch(`/api/v1${path}`, {
    ...options,
    method,
    headers: body ? { 'Content-Type': 'application/json' } : {},
    body: body ? JSON.stringify(body) : undefined
  });
  const result = await response.json().catch(() => ({ error: 'The server could not be reached.' }));
  if (!response.ok) throw new Error(result.error || 'Something went wrong. Please try again.');
  return result as T;
}
export async function copy(text: string | Promise<string>) {
  if (
    typeof text !== 'string' &&
    typeof ClipboardItem !== 'undefined' &&
    navigator.clipboard.write
  ) {
    // Start the clipboard operation during the click, before metadata fetching
    // completes. Safari requires this transient user activation.
    const payload = text.then((value) => new Blob([value], { type: 'text/plain' }));
    void payload.catch(() => {});
    await navigator.clipboard.write([new ClipboardItem({ 'text/plain': payload })]);
  } else {
    await navigator.clipboard.writeText(await text);
  }
}
export function saveFile(data: string, name: string, mime = 'application/json') {
  const url = URL.createObjectURL(new Blob([data], { type: mime }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
