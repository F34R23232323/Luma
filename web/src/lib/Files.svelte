<script lang="ts">
  import CodeStudio from './CodeStudio.svelte';
  import FileWorkspace from './FileWorkspace.svelte';
  import { fileContent, type WorkspaceFile } from './files.ts';
  import { api, bytes, copy, date } from './types.ts';
  import Icon from './Icon.svelte';
  let {
    active = false,
    canUpload = false,
    canShare = false,
    refresh = () => {},
    revision = 0,
    openFileId = '',
    editVideo = () => {}
  }: {
    active?: boolean;
    canUpload?: boolean;
    canShare?: boolean;
    refresh?: () => void;
    revision?: number;
    openFileId?: string;
    editVideo?: (file: WorkspaceFile, shareGif?: boolean) => void;
  } = $props();
  let files = $state<WorkspaceFile[]>([]);
  let more = $state(false);
  let page = $state(0);
  let search = $state('');
  let query = $state('');
  let busy = $state(false);
  let loading = $state(false);
  let error = $state('');
  let notice = $state('');
  let link = $state('');
  let mode = $state<'library' | 'paste'>('library');
  let selected = $state<WorkspaceFile | null>(null);
  let filename = $state('hello.ts');
  let source = $state(
    '// A little idea, ready to share.\nexport function greet(name: string) {\n  return `Hello, ${name}!`;\n}\n'
  );
  let days = $state(7);
  async function revise() {
    if (!selected) return;
    busy = true;
    error = '';
    try {
      const response = await fetch(fileContent(selected.id), { cache: 'no-store' });
      if (!response.ok) throw new Error('Could not open this paste. Try again.');
      source = await response.text();
      filename = selected.filename;
      mode = 'paste';
      link = '';
      notice =
        'Editing a new copy. Saving creates a new paste; the original and its links stay unchanged.';
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  let deleting = $state(false);
  let request = 0;
  const draftBytes = $derived(new TextEncoder().encode(source).length);
  async function load() {
    const ticket = ++request;
    loading = true;
    error = '';
    try {
      const data = await api<{ files: WorkspaceFile[]; more: boolean }>(
        `/files?page=${page}&q=${encodeURIComponent(query)}`
      );
      if (ticket !== request) return;
      files = data.files;
      more = data.more;
    } catch (e) {
      if (ticket === request) error = (e as Error).message;
    } finally {
      if (ticket === request) loading = false;
    }
  }
  $effect(() => {
    if (active) {
      void revision;
      void page;
      void query;
      void load();
    }
  });
  $effect(() => {
    if (!active || !openFileId) return;
    const id = openFileId;
    let current = true;
    mode = 'library';
    selected = null;
    link = '';
    deleting = false;
    void api<WorkspaceFile>(`/files/${encodeURIComponent(id)}`, 'GET', undefined, {
      cache: 'no-store'
    })
      .then((file) => {
        if (current) selected = file;
      })
      .catch((e) => {
        if (current) error = (e as Error).message;
      });
    return () => {
      current = false;
    };
  });
  async function upload(file: File) {
    busy = true;
    error = '';
    notice = '';
    link = '';
    try {
      if (file.size > 20 * 1024 * 1024)
        throw new Error('Files must be 20 MiB or smaller; your instance may have a lower limit.');
      const data = new FormData();
      data.append('file', file);
      const response = await fetch('/api/v1/files', { method: 'POST', body: data });
      const result = await response.json();
      if (!response.ok) throw new Error(result.error || 'Upload failed');
      selected = await api<WorkspaceFile>(`/files/${result.id}`);
      mode = 'library';
      page = 0;
      query = '';
      search = '';
      await load();
      refresh();
      notice = 'Saved privately. Create a share link when you are ready.';
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function share() {
    if (!selected) return;
    busy = true;
    error = '';
    try {
      const result = await api<{ url: string }>(`/files/${selected.id}/share`, 'POST', { days });
      link = result.url;
      selected = { ...selected, shared: true };
      notice =
        'Anyone with this link can view and download. Previous links for this file are now revoked.';
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function revoke() {
    if (!selected) return;
    busy = true;
    error = '';
    try {
      await api(`/files/${selected.id}/share`, 'DELETE');
      link = '';
      selected = { ...selected, shared: false };
      notice = 'Share link revoked.';
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function remove() {
    if (!selected) return;
    busy = true;
    error = '';
    try {
      await api(`/files/${selected.id}`, 'DELETE');
      selected = null;
      link = '';
      deleting = false;
      await load();
      refresh();
      notice = 'File deleted and its share link revoked.';
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function importCode(file: File) {
    error = '';
    try {
      if (file.size > 262144) throw new Error('Code files must be 256 KiB or smaller.');
      const text = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
      if (/[\x00-\x08\x0b\x0c\x0e-\x1f]/.test(text)) throw new Error('Choose a UTF-8 text file.');
      filename = file.name;
      source = text;
    } catch (e) {
      error = (e as Error).message;
    }
  }
</script>

<section class="files-workspace">
  <header class="intro">
    <div>
      <div class="eyebrow">BEYOND THE IMAGE</div>
      <h1>Files, meet ideas<span>.</span></h1>
      <p>A home for your clips, documents, and the code behind it all.</p>
    </div>
    <div class="intro-actions">
      {#if canUpload}<label class="upload-button">
          <Icon name="upload" size={16} /> Upload file<input
            type="file"
            disabled={busy}
            onchange={(e) => {
              const f = e.currentTarget.files?.[0];
              if (f) void upload(f);
              e.currentTarget.value = '';
            }}
          />
        </label><button
          class="primary"
          disabled={busy}
          onclick={() => {
            mode = 'paste';
            selected = null;
            link = '';
            deleting = false;
          }}
        >
          New code paste
        </button>{/if}
    </div>
  </header>
  <div class="tabs">
    <button class:chosen={mode === 'library'} onclick={() => (mode = 'library')}>
      Files & media
    </button>{#if canUpload}<button
        class:chosen={mode === 'paste'}
        onclick={() => (mode = 'paste')}
      >
        Code studio
      </button>{/if}<span>Private until you share</span>
  </div>
  {#if error}<p class="feedback error" role="alert">{error}</p>{/if}{#if notice}<p
      class="feedback"
      role="status"
    >
      {notice}
    </p>{/if}
  {#if mode === 'paste'}
    <div class="paste-heading">
      <div>
        <h2>Give your code a place.</h2>
        <p>
          Any UTF-8 code extension. Highlighting for recognized languages. Syntax diagnostics for
          JS, TS and JSON.
        </p>
      </div>
      <label class="import">
        Import code<input
          type="file"
          onchange={(e) => {
            const f = e.currentTarget.files?.[0];
            if (f) void importCode(f);
            e.currentTarget.value = '';
          }}
        />
      </label>
    </div>
    <div class="save-row">
      <label>
        Filename <input
          aria-label="Paste filename"
          bind:value={filename}
          maxlength="180"
          placeholder="example.py"
        />
      </label><span>{bytes(draftBytes)} / 256 KiB</span><button
        class="primary"
        disabled={busy || !source || draftBytes > 262144 || !filename.trim()}
        onclick={() => upload(new File([source], filename, { type: 'text/plain' }))}
      >
        {busy ? 'Saving…' : 'Save private paste'}
      </button>
    </div>
    <CodeStudio bind:source {filename} />
    <p class="hint">
      Draft stays in this tab while you browse the workspace. Save before refreshing. Invalid syntax
      can still be saved and shared.
    </p>
  {:else if selected}
    <div class="detail-heading">
      <button
        onclick={() => {
          selected = null;
          link = '';
          deleting = false;
        }}
      >
        ← All files
      </button>
      <h2>{selected.filename}</h2>
      <span>{bytes(selected.size)} · {date(selected.created_at)}</span>
    </div>
    <FileWorkspace file={selected}>
      {#snippet actions()}
        {#if selected?.kind === 'code' && canUpload}<button
            class="button"
            disabled={busy}
            onclick={revise}
          >
            Edit as new paste
          </button>{/if}
        {#if selected?.kind === 'video'}<button class="button" onclick={() => { editVideo(selected!); selected = null; }}>
            Edit video / make GIF
          </button>
          {#if canUpload && canShare}<button class="button" onclick={() => {
            editVideo(selected!, true);
            selected = null;
          }}>Create unlisted GIF link</button>{/if}{/if}
      {/snippet}
      {#snippet inspector()}
        <div class="share-panel">
          <div>
            <h3>{selected?.shared ? 'Sharing is enabled' : 'Only you can access this file'}</h3>
            <p>Links grant viewing and downloading until they expire or you revoke them.</p>
          </div>
          {#if canShare}<label>
              Link lifetime <select bind:value={days}>
                <option value={1}>1 day</option><option value={7}>7 days</option><option value={30}>
                  30 days
                </option><option value={365}>1 year</option>
              </select>
            </label><button class="primary" disabled={busy} onclick={share}>
              {selected?.shared ? 'Replace share link' : 'Create share link'}
            </button>{#if selected?.shared}<button disabled={busy} onclick={revoke}>
                Revoke link
              </button>{/if}{/if}
        </div>
        {#if link}<div class="link-row">
            <input aria-label="Share link" readonly value={link} /><button
              onclick={async () => {
                try {
                  await copy(link);
                  notice = 'Link copied';
                } catch {
                  error = 'Could not copy. Select the link and copy it manually.';
                }
              }}
            >
              Copy link
            </button><a href={link} target="_blank" rel="noreferrer">Open</a>
          </div>{/if}
        <div class="delete-row">
          {#if deleting}<span>Delete this file permanently?</span><button
              disabled={busy}
              onclick={remove}
            >
              Delete permanently
            </button><button onclick={() => (deleting = false)}>Cancel</button>{:else}<button
              onclick={() => (deleting = true)}
            >
              Delete file
            </button>{/if}
        </div>
      {/snippet}
    </FileWorkspace>
  {:else}
    <form
      class="search"
      onsubmit={(e) => {
        e.preventDefault();
        page = 0;
        query = search;
      }}
    >
      <label for="file-search">Find a file</label><input
        id="file-search"
        bind:value={search}
        placeholder="Search filenames…"
        maxlength="200"
      /><button>Search</button>
    </form>
    {#if loading}<p role="status">Loading files…</p>{:else if files.length}<div class="file-grid">
        {#each files as file}<button
            class="file-card"
            onclick={() => {
              selected = file;
              link = '';
              deleting = false;
            }}
          >
            <span class="kind">
              {file.kind === 'code'
                ? '〈 / 〉'
                : file.kind === 'audio'
                  ? '♪'
                  : file.kind === 'video'
                    ? '▷'
                    : file.kind === 'archive'
                      ? 'ZIP'
                      : 'PDF'}
            </span><strong>{file.filename}</strong><span>
              {bytes(file.size)} · {date(file.created_at)}
            </span><small>{file.shared ? 'Share link enabled' : 'Private'}</small>
          </button>{/each}
      </div>{:else}<div class="empty">
        <div class="empty-mark" aria-hidden="true">{`{ }`}</div>
        <h2>{query ? 'No matching files.' : 'More than pixels.'}</h2>
        <p>Drop an idea into Code studio, or upload your next clip, audio track, PDF, or ZIP.</p>
        <p class="hint">Files up to 20 MiB · Code up to 256 KiB · Instance limits apply</p>
      </div>{/if}
    <div class="pagination">
      <button disabled={page === 0 || loading} onclick={() => page--}>Previous</button><span>
        Page {page + 1}
      </span><button disabled={!more || loading} onclick={() => page++}>Next</button>
    </div>
    <p class="hint">
      MP4, WebM, MP3, M4A, WAV, Ogg, Opus, FLAC, PDF, ZIP and UTF-8 text/code. Playback depends on
      your browser and codec. Image uploads and editing remain in the image library.
    </p>
  {/if}
</section>

<style>
  .files-workspace {
    max-width: 1500px;
    margin: 0 auto;
    padding: 8px 0 40px;
    min-width: 0;
  }
  .intro {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    padding: 18px 0 30px;
  }
  .eyebrow {
    font-size: 10px;
    letter-spacing: 0.18em;
    color: var(--accent, #b7a1ff);
  }
  h1 {
    font-size: clamp(30px, 3vw, 44px);
    letter-spacing: -0.045em;
    margin: 12px 0;
  }
  h1 span {
    color: var(--accent, #b7a1ff);
  }
  p {
    color: var(--muted, #aaa2b9);
    font-size: 13px;
    line-height: 1.6;
  }
  .intro-actions,
  .save-row,
  .detail-heading,
  .share-panel,
  .link-row,
  .delete-row,
  .pagination,
  .search {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .intro-actions {
    flex-shrink: 0;
  }
  button,
  .upload-button,
  .import {
    border: 1px solid var(--border, #383241);
    padding: 10px 14px;
    border-radius: 10px;
    cursor: pointer;
    background: var(--surface, #211e2a);
    color: inherit;
    font-size: 12px;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .primary {
    background: var(--accent, #b7a1ff);
    color: #171220;
    border-color: transparent;
    font-weight: 650;
  }
  .upload-button {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .upload-button input,
  .import input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .upload-button:focus-within,
  .import:focus-within {
    outline: 2px solid var(--accent, #b7a1ff);
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 8px;
    border-bottom: 1px solid var(--border, #383241);
    margin-bottom: 26px;
    padding-bottom: 12px;
  }
  .tabs button {
    background: transparent;
    border-color: transparent;
  }
  .tabs button.chosen {
    background: var(--surface, #211e2a);
    color: var(--accent, #b7a1ff);
  }
  .tabs > span {
    margin-left: auto;
    font-size: 11px;
    color: var(--muted, #aaa2b9);
  }
  .paste-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  h2 {
    font-size: 22px;
    letter-spacing: -0.03em;
    margin: 0;
  }
  .save-row {
    padding: 18px 0;
  }
  .save-row label {
    display: flex;
    gap: 12px;
    align-items: center;
    font-size: 12px;
  }
  .save-row span {
    font-size: 11px;
    color: var(--muted, #aaa2b9);
    margin-right: auto;
  }
  input,
  select {
    border: 1px solid var(--border, #383241);
    border-radius: 8px;
    background: var(--surface, #211e2a);
    color: inherit;
    padding: 10px 12px;
    min-width: 0;
  }
  .hint {
    font-size: 11px;
  }
  .search {
    margin: 0 0 22px;
    font-size: 12px;
  }
  .search input {
    flex: 1;
  }
  .file-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 14px;
  }
  .file-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    gap: 12px;
    padding: 22px;
    min-width: 0;
  }
  .file-card:hover {
    border-color: var(--accent, #b7a1ff);
  }
  .file-card strong {
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  .file-card > span:not(.kind),
  .file-card small {
    font-size: 11px;
    color: var(--muted, #aaa2b9);
  }
  .file-card .kind {
    font:
      28px Consolas,
      monospace;
    color: var(--accent, #b7a1ff);
    margin-bottom: 12px;
  }
  .file-card small {
    padding-top: 12px;
    border-top: 1px solid var(--border, #383241);
    width: 100%;
  }
  .empty {
    padding: 60px 20px;
    text-align: center;
    border: 1px dashed var(--border, #383241);
    border-radius: 18px;
  }
  .empty-mark {
    font:
      60px Consolas,
      monospace;
    color: var(--accent, #b7a1ff);
    margin-bottom: 18px;
  }
  .pagination {
    justify-content: flex-end;
    margin: 20px 0;
    font-size: 12px;
  }
  .detail-heading {
    margin-bottom: 24px;
  }
  .detail-heading h2 {
    overflow-wrap: anywhere;
    flex: 1;
  }
  .detail-heading > span {
    font-size: 12px;
    color: var(--muted, #aaa2b9);
  }
  .share-panel {
    padding: 24px 0;
    margin-top: 18px;
    border-top: 1px solid var(--border, #383241);
  }
  .share-panel > div {
    margin-right: auto;
  }
  .share-panel h3 {
    font-size: 16px;
    margin: 0;
  }
  .share-panel label {
    font-size: 12px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .link-row input {
    flex: 1;
  }
  .delete-row {
    justify-content: flex-end;
    margin-top: 30px;
    font-size: 12px;
  }
  .feedback {
    padding: 12px 16px;
    border: 1px solid var(--border, #383241);
    border-radius: 10px;
  }
  .error {
    color: var(--danger, #f5a2ad);
  }
  @media (max-width: 700px) {
    .intro {
      align-items: flex-start;
      flex-direction: column;
    }
    .intro-actions {
      flex-wrap: wrap;
    }
    .tabs > span {
      display: none;
    }
    .save-row label {
      width: 100%;
    }
    .save-row input {
      flex: 1;
    }
    .detail-heading {
      align-items: flex-start;
      flex-direction: column;
    }
    .file-grid {
      grid-template-columns: 1fr;
    }
    .link-row {
      align-items: stretch;
    }
    .link-row input {
      width: 100%;
      flex-basis: 100%;
    }
  }
</style>
