<script lang="ts">
  import type { Snippet } from 'svelte';
  import FilePreview from './FilePreview.svelte';
  import Icon from './Icon.svelte';
  import { fileContent, type WorkspaceFile } from './files';
  import { bytes, date } from './types';

  let {
    file,
    actions,
    inspector
  }: {
    file: WorkspaceFile;
    actions?: Snippet;
    inspector?: Snippet;
  } = $props();
  let details = $state(true);
  const description = $derived(
    file.kind === 'video'
      ? 'Play your original, or open the video editor to trim a clip, make a GIF or capture a frame.'
      : file.kind === 'code'
        ? 'Inspect your code and syntax diagnostics. Edit as a new paste to keep the original intact.'
        : file.kind === 'audio'
          ? 'Play and seek through your original audio. Audio editing is not available.'
          : 'Download the original file. PDF and ZIP editing and embedded previews are not available.'
  );
</script>

<section class="file-workspace" aria-label="File workspace">
  <header class="file-toolbar">
    <div class="file-title">
      <Icon name={file.kind === 'code' ? 'code' : 'file'} /><strong>{file.filename}</strong><span>
        {file.kind}
      </span>
    </div>
    <div class="file-actions">
      {@render actions?.()}
      <a
        class="button primary"
        aria-label={`Download ${file.filename}`}
        href={fileContent(file.id, '', true)}
      >
        <Icon name="download" size={16} />Download
      </a>
      <button class="button" aria-pressed={details} onclick={() => (details = !details)}>
        <Icon name="info" size={16} />Details
      </button>
    </div>
  </header>
  <div class="file-body" class:details>
    <div class="file-canvas">
      <div class="canvas-toolbar">
        <span>Original</span><span>
          {bytes(file.size)} · {file.kind === 'code' ? 'Read-only preview' : 'Original file'}
        </span>
      </div>
      <div class="file-stage"><FilePreview {file} showDownload={false} /></div>
    </div>
    {#if details}<aside aria-label="File details">
        <h3>File details</h3>
        <dl>
          <dt>Filename</dt>
          <dd>{file.filename}</dd>
          <dt>Format</dt>
          <dd>{file.mime}</dd>
          <dt>Size</dt>
          <dd>{bytes(file.size)}</dd>
          <dt>Added</dt>
          <dd>{date(file.created_at)}</dd>
          <dt>Access</dt>
          <dd>
            <Icon name={file.shared ? 'link' : 'lock'} size={14} />{file.shared
              ? 'Share link enabled'
              : 'Private'}
          </dd>
        </dl>
        <p>{description}</p>
        {@render inspector?.()}
      </aside>{/if}
  </div>
</section>

<style>
  .file-workspace {
    border: 1px solid var(--border);
    border-radius: 16px;
    overflow: hidden;
    background: var(--surface);
    min-width: 0;
  }
  .file-toolbar,
  .file-actions,
  .file-title,
  .canvas-toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .file-toolbar {
    padding: 16px;
    justify-content: space-between;
    border-bottom: 1px solid var(--border);
  }
  .file-title {
    min-width: 0;
    flex: 1;
  }
  .file-title strong {
    overflow-wrap: anywhere;
    min-width: 0;
    font-size: 14px;
  }
  .file-title span {
    color: var(--accent);
    background: var(--surface-hover);
    border-radius: 5px;
    padding: 4px 7px;
    font-size: 11px;
    text-transform: uppercase;
  }
  .file-actions {
    gap: 8px;
  }
  .file-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  .file-body.details {
    grid-template-columns: minmax(0, 1fr) 300px;
  }
  .file-canvas {
    min-width: 0;
    background: var(--bg);
  }
  .canvas-toolbar {
    justify-content: space-between;
    padding: 12px 18px;
    border-bottom: 1px solid var(--border);
    color: var(--muted);
    font-size: 12px;
  }
  .file-stage {
    padding: 24px;
    min-height: 380px;
    display: grid;
    align-items: center;
  }
  .file-stage :global(.file-preview) {
    width: 100%;
  }
  aside {
    min-width: 0;
    padding: 20px;
    border-left: 1px solid var(--border);
  }
  h3 {
    font-size: 14px;
    margin: 0 0 22px;
  }
  dl {
    margin: 0;
    font-size: 12px;
  }
  dt {
    color: var(--muted);
    margin-top: 16px;
  }
  dd {
    margin: 5px 0 0;
    overflow-wrap: anywhere;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  p {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.6;
    margin-top: 24px;
  }
  @media (max-width: 800px) {
    .file-body.details {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      border-left: 0;
      border-top: 1px solid var(--border);
    }
    .file-toolbar {
      align-items: flex-start;
      flex-direction: column;
    }
    .file-stage {
      padding: 12px;
      min-height: 240px;
    }
  }
</style>
