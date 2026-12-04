<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import FilePreview from '#lib/FilePreview.svelte';
  import Brand from '#lib/Brand.svelte';
  import { branding } from '#lib/branding.ts';
  import { api } from '#lib/types.ts';
  import type { WorkspaceFile } from '#lib/files.ts';
  let file = $state<WorkspaceFile | null>(null);
  let token = $state('');
  let error = $state('');
  onMount(() => {
    let live = true;
    const open = async () => {
      file = null;
      error = '';
      token = location.hash.slice(1);
      try {
        const result = await api<WorkspaceFile>(
          `/files/${encodeURIComponent(page.params.id || '')}?token=${encodeURIComponent(token)}`
        );
        if (live) file = result;
      } catch (e) {
        if (live) error = (e as Error).message;
      }
    };
    void open();
    window.addEventListener('hashchange', open);
    return () => {
      live = false;
      window.removeEventListener('hashchange', open);
    };
  });
</script>

<svelte:head>
  <title>{file?.filename || 'Shared file'} · {$branding.name}</title><meta
    name="robots"
    content="noindex,nofollow"
  /><meta name="referrer" content="no-referrer" />
</svelte:head>
<main>
  <header>
    <a href="/" aria-label="Open workspace"><Brand /></a><span>FILE & CODE SHARING</span>
  </header>
  {#if error}<section role="alert">
      <h1>This file is unavailable.</h1>
      <p>{error}</p>
      <p>The link may have expired or been revoked.</p>
    </section>{:else if file}<h1>{file.filename}</h1>
    <p class="note">Shared file · Download only from people you trust.</p>
    <FilePreview {file} {token} />{:else}<p role="status">Opening shared file…</p>{/if}
</main>

<style>
  main {
    max-width: 1280px;
    margin: auto;
    padding: 32px clamp(16px, 4vw, 60px);
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding-bottom: 40px;
  }
  header span {
    font-size: 10px;
    letter-spacing: 0.16em;
    color: var(--muted, #aaa2b9);
  }
  h1 {
    font-size: clamp(24px, 4vw, 38px);
    letter-spacing: -0.04em;
    overflow-wrap: anywhere;
  }
  .note,
  p {
    color: var(--muted, #aaa2b9);
    font-size: 13px;
  }
  .note {
    margin-bottom: 24px;
  }
  section {
    padding: 60px 0;
  }
</style>
