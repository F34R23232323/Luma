import { writable } from 'svelte/store';
import { api } from './types';
export type Branding = {
  name: string;
  accent: string;
  background: string | null;
  description: string;
  login_heading: string;
  login_subtitle: string;
  footer: string;
  support_url: string;
  terms_url: string;
  privacy_url: string;
  social_links: { label: string; url: string }[];
  default_theme: string;
  logo: string | null;
  favicon: string | null;
  font: string | null;
};
export const defaultBranding: Branding = {
  name: 'Luma',
  accent: '#b7a1ff',
  background: null,
  description: 'A little space for your images.',
  login_heading: 'Your images.\nA place to belong.',
  login_subtitle: 'A thoughtful home for the things you create.',
  footer: 'Made for the way you create.',
  support_url: '',
  terms_url: '',
  privacy_url: '',
  social_links: [],
  default_theme: 'midnight',
  logo: null,
  favicon: null,
  font: null
};
export const branding = writable<Branding>(defaultBranding);
export const brandAsset = (id: string) => `/api/v1/brand-assets/${encodeURIComponent(id)}`;
export async function loadBranding() {
  const value = await api<Branding>('/branding');
  branding.set(value);
  return value;
}
