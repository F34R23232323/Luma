<script lang="ts">
  import CodeStudio from './CodeStudio.svelte';
  import { fileContent, type WorkspaceFile } from './files.ts';
  import { bytes } from './types.ts';
  let {
    file,
    token = '',
    showDownload = true
  }: { file: WorkspaceFile; token?: string; showDownload?: boolean } = $props();
  let source = $state('');
  let error = $state('');
  let loading = $state(false);
  $effect(() => {
    const controller = new AbortController();
    source = '';
    error = '';
    loading = false;
    if (file.kind === 'code') {
      loading = true;
      fetch(fileContent(file.id, token), { signal: controller.signal, cache: 'no-store' })
        .then(async (r) => {
          if (!r.ok) throw new Error('This file is unavailable or its link has expired.');
          const text = await r.text();
          if (controller.signal.aborted) return;
          source = text;
          loading = false;
        })
        .catch((e) => {
          if (!controller.signal.aborted) {
            error = e.message;
            loading = false;
          }
        });
    }
    return () => controller.abort();
  });
</script>

<div class="file-preview">
  {#if error}<p role="alert">{error}</p>{:else if loading}<p role="status">
      Opening code…
    </p>{:else if file.kind === 'code'}<CodeStudio
      {source}
      filename={file.filename}
      readonly
    />{:else if file.kind === 'video'}<video
      controls
      preload="metadata"
      src={fileContent(file.id, token)}
      onerror={() => (error = 'Your browser could not play this file. Try downloading it.')}
    >
      <track kind="captions" />Your browser does not support this video.
    </video>{:else if file.kind === 'audio'}<div class="audio-art" aria-hidden="true">♪</div>
    <audio
      controls
      preload="metadata"
      src={fileContent(file.id, token)}
      onerror={() => (error = 'Your browser could not play this file. Try downloading it.')}
    ></audio>{:else}<div class="document">
      <strong>{file.kind === 'archive' ? 'ZIP archive' : 'PDF document'}</strong>
      <p>{bytes(file.size)} · Original file, ready to download.</p>
      <p>Documents are downloaded without running embedded content in Luma.</p>
    </div>{/if}
  {#if showDownload}<a class="download" href={fileContent(file.id, token, true)}>
      Download {file.filename}
    </a>{/if}
</div>

<style>
  .file-preview {
    min-width: 0;
  }
  .file-preview video {
    display: block;
    width: 100%;
    max-height: 65vh;
    border-radius: 16px;
    background: #100e17;
  }
  .file-preview audio {
    width: 100%;
  }
  .audio-art {
    height: 180px;
    display: grid;
    place-items: center;
    font-size: 90px;
    color: var(--accent, #b7a1ff);
    background: var(--surface, #201d2a);
    border-radius: 16px;
    margin-bottom: 20px;
  }
  .document {
    padding: 48px 24px;
    border: 1px solid var(--border, #383241);
    border-radius: 16px;
    text-align: center;
  }
  .document strong {
    font-size: 28px;
  }
  .download {
    display: inline-block;
    margin-top: 18px;
    overflow-wrap: anywhere;
  }
  .file-preview p {
    color: var(--muted, #aaa2b9);
  }
</style>
