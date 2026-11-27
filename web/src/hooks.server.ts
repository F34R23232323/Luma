import type { Handle } from '@sveltejs/kit/hooks';
import { API_URL } from '$app/env/private';
import { proxy } from '#lib/proxy.server.ts';
import { unavailableResponse } from '#lib/service-unavailable.server.ts';
export const handle: Handle = async ({ event, resolve }) => {
  const host = event.request.headers.get('host') || '';
  if (
    ['/api/', '/i/', '/t/', '/s/', '/r/', '/img/', '/media/', '/.well-known/luma-domain'].some(
      (p) => event.url.pathname.startsWith(p)
    )
  ) {
    const target = new URL(event.url.pathname + event.url.search, API_URL);
    try {
      return await proxy(event.request, target, event.getClientAddress());
    } catch {
      return Response.json(
        { success: false, error: 'The image service is unavailable. Please try again shortly.' },
        { status: 503 }
      );
    }
  }
  try {
    const check = await fetch(`${API_URL}/api/v1/domain-host?host=${encodeURIComponent(host)}`, {
      signal: AbortSignal.timeout(5000)
    });
    if (check.status >= 500) {
      if (event.request.headers.get('accept')?.includes('text/html')) return unavailableResponse();
      return Response.json(
        { success: false, error: 'The image service is unavailable. Please try again shortly.' },
        { status: 503 }
      );
    }
    if (!check.ok)
      return Response.json(
        { success: false, error: 'This hostname is not verified for this instance.' },
        { status: 421 }
      );
    const domain = await check.json();
    if (domain.kind !== 'application')
      return Response.json(
        {
          success: false,
          error: 'This domain serves images. Use the primary application to sign in.',
          application_url: domain.application_url
        },
        { status: 421 }
      );
  } catch {
    if (event.request.headers.get('accept')?.includes('text/html')) return unavailableResponse();
    return Response.json(
      { success: false, error: 'The image service is unavailable. Please try again shortly.' },
      { status: 503 }
    );
  }
  const response = await resolve(event);
  response.headers.set('X-Content-Type-Options', 'nosniff');
  response.headers.set('Referrer-Policy', 'no-referrer');
  response.headers.set('X-Frame-Options', 'DENY');
  return response;
};
