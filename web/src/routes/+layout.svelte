<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte';
  import '@fontsource-variable/inter';
  import '../app.css';
  import '../motion.css';
  import { branding, brandAsset, loadBranding } from '#lib/branding.ts';
  import type { LayoutData } from './$types';
  let { children, data }: { children: Snippet; data: LayoutData } = $props();
  untrack(()=>branding.set(data.branding));
  $effect(()=>branding.set(data.branding));
  onMount(() => {
    void loadBranding().catch(() => {});
    if (
      isSecureContext &&
      'serviceWorker' in navigator &&
      localStorage.getItem('luma-offline') === 'enabled'
    )
      void navigator.serviceWorker.register('/luma-sw.js', { scope: '/' }).catch(() => {});
  });
  $effect(() => {
    if (typeof document === 'undefined') return;
    const value = $branding;
    if (value.background) document.documentElement.style.setProperty('--bg', value.background);
    else document.documentElement.style.removeProperty('--bg');
    if (document.documentElement.dataset.personalAccent !== 'true')
      document.documentElement.style.setProperty('--accent', value.accent);
    if (!document.documentElement.dataset.theme)
      document.documentElement.dataset.theme =
        value.default_theme === 'system'
          ? matchMedia('(prefers-color-scheme: light)').matches
            ? 'light'
            : 'midnight'
          : value.default_theme;
    let cancelled = false;
    let face: FontFace | null = null;
    document.documentElement.style.removeProperty('font-family');
    if (value.font) {
      face = new FontFace('Luma Brand', `url("${brandAsset(value.font)}")`);
      void face
        .load()
        .then((loaded) => {
          if (!cancelled) {
            document.fonts.add(loaded);
            document.documentElement.style.fontFamily =
              '"Luma Brand", "Inter Variable", sans-serif';
          }
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
      if (face) document.fonts.delete(face);
    };
  });
</script>

<svelte:head>
  <link rel="icon" href={$branding.favicon ? brandAsset($branding.favicon) : '/favicon.svg'} /><meta
    name="theme-color"
    content={$branding.background || '#0b0c10'}
  />
</svelte:head>

{@render children()}
