<script lang="ts">
  import { bytes } from './types';
  import { fileContent, type WorkspaceFile } from './files';
  import FileWorkspace from './FileWorkspace.svelte';
  import Modal from './Modal.svelte';
  let {
    search = '',
    revision = 0,
    editVideo,
    canLinkGif = false,
    count = () => {},
    openFileId = ''
  }: {
    search?: string;
    revision?: number;
    editVideo: (file: WorkspaceFile, shareGif?: boolean) => void;
    canLinkGif?: boolean;
    count?: (n: number) => void;
    openFileId?: string;
  } = $props();
  let files = $state<WorkspaceFile[]>([]),
    selected = $state<WorkspaceFile | null>(null);
  let page = $state(0),
    more = $state(false),
    loading = $state(false),
    error = $state('');
  $effect(() => {
    if (!openFileId) return;
    const controller = new AbortController();
    void fetch(`/api/v1/files/${encodeURIComponent(openFileId)}`, {
      cache: 'no-store',
      signal: controller.signal
    })
      .then(async (r) => {
        if (!r.ok) throw new Error('This file is unavailable.');
        return r.json();
      })
      .then((file) => {
        if (!controller.signal.aborted) selected = file;
      })
      .catch((e) => {
        if (!controller.signal.aborted) error = e.message;
      });
    return () => controller.abort();
  });
  $effect(() => {
    void search;
    page = 0;
  });
  $effect(() => {
    void revision;
    const controller = new AbortController();
    loading = true;
    error = '';
    void fetch(`/api/v1/files?page=${page}&q=${encodeURIComponent(search)}`, {
      cache: 'no-store',
      signal: controller.signal
    })
      .then(async (r) => {
        if (!r.ok) throw new Error((await r.json()).error || 'Could not load media.');
        return r.json();
      })
      .then((data) => {
        if (!controller.signal.aborted) {
          files = data.files || [];
          more = !!data.more;
          count(files.length);
        }
      })
      .catch((e) => {
        if (!controller.signal.aborted) error = e.message;
      })
      .finally(() => {
        if (!controller.signal.aborted) loading = false;
      });
    return () => controller.abort();
  });
</script>

<section class="media-library" aria-label="Videos and files">
  <header>
    <div>
      <h2>Videos, audio &amp; files</h2>
      <p>Your uploaded originals, alongside your images.</p>
    </div>
    <a href="/workspace/files">Manage files &amp; sharing →</a>
  </header>
  {#if error}<p role="alert">{error}</p>{:else if loading && !files.length}<p role="status">
      Loading media…
    </p>{:else if files.length}
    <div class="file-cards">
      {#each files as file (file.id)}<article>
          <button
            class="preview"
            aria-label={`Open media ${file.filename}`}
            onclick={() => (selected = file)}
          >
            {#if file.kind === 'video'}<video
                src={fileContent(file.id)}
                preload="metadata"
                muted
                playsinline
                onloadedmetadata={(event) => {
                  const video = event.currentTarget;
                  if (Number.isFinite(video.duration) && video.duration > 0) {
                    video.currentTime = Math.min(0.1, video.duration / 2);
                  }
                }}
                tabindex="-1"
              >
                <track kind="captions" />
              </video><span class="play">▷</span>{:else}<span class="symbol">
                {file.kind === 'audio'
                  ? '♪'
                  : file.kind === 'code'
                    ? '〈/〉'
                    : file.kind === 'archive'
                      ? 'ZIP'
                      : 'PDF'}
              </span>{/if}
            <span class="badge">{file.kind} · Private</span>
          </button>
          <div class="caption"><strong>{file.filename}</strong><span>{bytes(file.size)}</span></div>
          <div class="actions">
            <button onclick={() => (selected = file)}>
              Open
            </button>{#if file.kind === 'video'}<button onclick={() => editVideo(file)}>
                Edit / make GIF
              </button>{#if canLinkGif}
                <button class="gif-link" onclick={() => editVideo(file, true)}
                  title="Create and copy a GIF anyone with the link can view">Create unlisted GIF link</button>
              {/if}{/if}<a href={fileContent(file.id, '', true)}>Download</a>
          </div>
        </article>{/each}
    </div>
  {:else}<p class="empty">
      No {search ? 'matching ' : ''}files yet. Upload a video, audio track or document using the
      library upload button.
    </p>{/if}
  {#if more || page > 0}<nav aria-label="Media pages">
      <button disabled={!page || loading} onclick={() => page--}>Previous files</button><span>
        Page {page + 1}
      </span><button disabled={!more || loading} onclick={() => page++}>Next files</button>
    </nav>{/if}
</section>
{#if selected}<Modal
    title={selected.filename}
    close={() => (selected = null)}
    wide
    class="file-workspace-modal"
  >
    <FileWorkspace file={selected}>
      {#snippet actions()}
        {#if selected?.kind === 'video'}<button
            class="button"
            onclick={() => {
              const file = selected!;
              selected = null;
              editVideo(file);
            }}
          >
            Edit video / make GIF
          </button>
          {#if canLinkGif}<button class="button" onclick={() => {
            const file = selected!;
            selected = null;
            editVideo(file, true);
          }}>Create unlisted GIF link</button>{/if}{/if}
        {#if selected?.kind === 'code'}<a
            class="button"
            href={'/workspace/files?file=' + selected.id}
          >
            Open code studio
          </a>{/if}
      {/snippet}
      {#snippet inspector()}
        <a class="button" href={'/workspace/files?file=' + selected?.id}>Manage sharing</a>
      {/snippet}
    </FileWorkspace>
  </Modal>{/if}

<style>
  .media-library {
    margin: 24px 0 32px;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 18px;
    margin-bottom: 18px;
  }
  h2 {
    font-size: 18px;
    margin: 0;
  }
  p {
    color: var(--muted);
    font-size: 13px;
  }
  header a,
  .actions a {
    color: var(--accent);
    font-size: 12px;
  }
  .file-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 18px;
  }
  article {
    border: 1px solid var(--border);
    border-radius: 14px;
    overflow: hidden;
    background: var(--panel, var(--bg));
  }
  .preview {
    width: 100%;
    height: 150px;
    position: relative;
    background: #14121f;
    color: #b7a1ff;
    border: 0;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .preview video {
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
  }
  .play {
    position: absolute;
    font-size: 46px;
  }
  .symbol {
    font-size: 36px;
  }
  .badge {
    position: absolute;
    bottom: 10px;
    left: 10px;
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    background: #14121f;
    padding: 5px 8px;
    border-radius: 5px;
  }
  .caption {
    padding: 14px;
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .caption strong {
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .caption span {
    font-size: 11px;
    color: var(--muted);
    white-space: nowrap;
  }
  .actions {
    padding: 0 14px 14px;
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .actions button,
  nav button {
    background: transparent;
    border: 0;
    color: var(--text);
    font-size: 12px;
    cursor: pointer;
  }
  .actions button:hover, .actions .gif-link {
    color: var(--accent);
  }
  nav {
    display: flex;
    justify-content: flex-end;
    gap: 16px;
    margin: 15px 0;
    font-size: 12px;
  }
  :global(.modal.file-workspace-modal) {
    width: min(1400px, 96vw);
    max-width: 1400px;
  }
  .empty {
    padding: 15px 0;
  }
  @media (max-width: 600px) {
    header {
      align-items: flex-start;
      flex-direction: column;
    }
    .file-cards {
      grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    }
    .caption {
      flex-direction: column;
    }
  }
</style>
