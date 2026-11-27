import { error, redirect } from '@sveltejs/kit';
import { API_URL } from '$app/env/private';
import { direct } from '#lib/types.ts';
import type { PageServerLoad } from './$types';
type PublicImage = {
  id: string;
  custom_slug?: string | null;
  title: string;
  extension: string;
  width: number;
  height: number;
  size: number;
  mime: string;
  allow_download: boolean;
  allow_transform: boolean;
  description?: string;
  metadata?: Record<string, unknown>;
  original_filename?: string;
  sha256?: string;
};
type Challenge = {
  id: string;
  password_required: boolean;
  sign_in_required: boolean;
  alias: string | null;
};
export const load: PageServerLoad = async ({ params, url, request, setHeaders }) => {
  setHeaders({ 'cache-control': 'private, no-store' });
  const share = url.searchParams.get('share');
  const album = url.searchParams.get('album');
  const query = new URLSearchParams();
  if (share) query.set('share', share);
  if (album) query.set('album', album);
  const version = url.searchParams.get('version');
  if (version) query.set('version', version);
  const suffix = query.size ? '?' + query.toString() : '';
  let response: Response;
  try {
    response = await fetch(`${API_URL}/api/v1/public/${encodeURIComponent(params.id)}${suffix}`, {
      headers: { cookie: request.headers.get('cookie') || '' }
    });
  } catch {
    error(503, 'The image service is temporarily unavailable.');
  }
  if (response.status === 401 && album) redirect(303, `/album/${encodeURIComponent(album)}`);
  if ([401, 403].includes(response.status) && share) {
    const challenge = await fetch(
      `${API_URL}/api/v1/public/share?share=${encodeURIComponent(share)}`
    );
    if (challenge.ok)
      return {
        image: null as PublicImage | null,
        challenge: (await challenge.json()) as Challenge,
        share,
        album,
        src: '',
        origin: url.origin
      };
  }
  if (!response.ok)
    error(
      [400, 401, 403, 404, 410, 429].includes(response.status) ? response.status : 503,
      response.status === 410
        ? 'This share has expired or reached its limit.'
        : response.status === 404
          ? 'This image is private, expired or no longer available.'
          : 'This image could not be loaded.'
    );
  const image = (await response.json()) as PublicImage;
  return {
    image,
    challenge: null as Challenge | null,
    share,
    album,
    src: `${direct(image)}${suffix}`,
    origin: url.origin
  };
};
