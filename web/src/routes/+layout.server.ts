import { API_URL } from '$app/env/private';
import { defaultBranding, type Branding } from '#lib/branding.ts';
export async function load() {
  try {
    const response = await fetch(`${API_URL}/api/v1/branding`, {
      signal: AbortSignal.timeout(5000)
    });
    if (response.ok) return { branding: (await response.json()) as Branding };
  } catch {}
  return { branding: defaultBranding };
}
