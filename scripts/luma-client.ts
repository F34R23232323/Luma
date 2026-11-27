/** Node 22+ / TypeScript client. Keep tokens on a trusted server, never in public JS. */
export class Luma {
  private readonly origin: string;
  constructor(url: string, private readonly token: string) {
    const base = new URL(url);
    if (!['https:', 'http:'].includes(base.protocol) || base.username || base.password || base.search || base.hash || base.pathname !== '/')
      throw new Error('Use your instance root URL. HTTP is only for local development.');
    this.origin = base.origin;
  }
  async request<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
    if (!path.startsWith('/api/v1/') || /[\r\n]/.test(path)) throw new Error('Use an /api/v1/ path.');
    const form = body instanceof FormData;
    const response = await fetch(this.origin + path, {
      method, redirect: 'error', signal: AbortSignal.timeout(60000),
      headers: { Authorization: `Bearer ${this.token}`, ...(form ? {} : { 'Content-Type': 'application/json' }) },
      body: form ? body : body === undefined ? undefined : JSON.stringify(body),
    });
    const result = await response.json();
    if (!response.ok) throw new Error(`Luma ${response.status}: ${result.error || 'Request failed'}`);
    return result as T;
  }
  images(filters: Record<string, string> = {}) {
    return this.request<{ images: unknown[]; total: number }>('/api/v1/images?' + new URLSearchParams(filters));
  }
  upload(file: Blob, filename: string, visibility: 'private' | 'unlisted' | 'public' = 'private', folder?: string) {
    const form = new FormData(); form.set('file', file, filename);
    const query = new URLSearchParams({ visibility }); if (folder) query.set('folder', folder);
    return this.request<{ id: string; url: string; viewer_url: string; thumbnail_url: string }>('/api/v1/upload?' + query, 'POST', form);
  }
}
