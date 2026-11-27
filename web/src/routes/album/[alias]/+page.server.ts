import { error } from '@sveltejs/kit';
import { API_URL } from '$app/env/private';
import type { PageServerLoad } from './$types';
export const load: PageServerLoad = async ({ params, url, request, setHeaders }) => {
  setHeaders({ 'cache-control': 'private, no-store' });
  const page = Math.max(0, Number.parseInt(url.searchParams.get('page') || '0') || 0);
  let response: Response;
  try {
    response = await fetch(
      `${API_URL}/api/v1/public/albums/${encodeURIComponent(params.alias)}?page=${page}`,
      { headers: { cookie: request.headers.get('cookie') || '' } }
    );
  } catch {
    error(503, 'The album service is temporarily unavailable.');
  }
  if (!response.ok)
    error(
      response.status === 404 ? 404 : 503,
      response.status === 404
        ? 'This album is expired or no longer available.'
        : 'This album could not be loaded.'
    );
  const result = (await response.json()) as {
    locked: boolean;
    password_required?: boolean;
    album?: { title: string; description: string; alias: string; cover_image: string | null };
    images?: {
      id: string;
      title: string;
      extension: string;
      width: number;
      height: number;
      size: number;
    }[];
    page?: number;
    has_more?: boolean;
  };
  return { ...result, alias: params.alias, origin: url.origin };
};
