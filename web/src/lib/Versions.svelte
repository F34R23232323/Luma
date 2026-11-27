<script lang="ts">
  import { onMount } from 'svelte';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import { api, bytes, date, direct, copy, refreshImageSlug, type Media } from './types';
  type Version = {
    id: string;
    label: string;
    filename: string;
    extension: string;
    size: number;
    width: number;
    height: number;
    created_at: string;
  };
  let { image, close, toast }: { image: Media; close: () => void; toast: (s: string) => void } =
    $props();
  let versions = $state<Version[]>([]);
  let selected = $state<Version | null>(null);
  let loading = $state(true);
  let error = $state('');
  let confirm = $state(false);
  let busy = $state(false);
  const url = $derived(
    selected ? `${direct(image, selected.extension)}?version=${selected.id}` : direct(image)
  );
  onMount(async () => {
    try {
      versions = await api<Version[]>(`/images/${image.id}/versions`);
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  });
  async function remove() {
    if (!selected) return;
    busy = true;
    try {
      await api(`/images/${image.id}/versions/${selected.id}`, 'DELETE');
      versions = versions.filter((v) => v.id !== selected?.id);
      selected = null;
      confirm = false;
      toast('Version deleted');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<Modal
  title="Version history"
  subtitle="Saved edits inherit this image’s visibility and expiration. Your original remains unchanged."
  close={() => {
    if (!busy) close();
  }}
  wide
>
  {#if error}<p class="error-message" role="alert">{error}</p>{/if}
  <div class="version-layout">
    <nav aria-label="Image versions">
      <button
        class:active={!selected}
        onclick={() => {
          selected = null;
          confirm = false;
        }}
      >
        <Icon name="image" /><span>
          Original<small>{image.width} × {image.height} · {bytes(image.size)}</small>
        </span>
      </button>
      {#each versions as version, index}<button
          class:active={selected?.id === version.id}
          onclick={() => {
            selected = version;
            confirm = false;
          }}
        >
          <Icon name="history" /><span>
            {version.label || `Version ${versions.length - index}`}<small>
              {date(version.created_at)} · {bytes(version.size)}
            </small>
          </span>
        </button>{/each}
      {#if loading}<p>Loading versions…</p>{:else if !versions.length}<p>
          Save an edit as a version to keep it here alongside the original.
        </p>{/if}
    </nav>
    <div class="version-preview">
      <img src={url} alt={selected?.label || 'Original image'} />
      <p>
        {selected
          ? `${selected.width} × ${selected.height} · ${selected.extension.toUpperCase()}`
          : 'Original image'}
      </p>
    </div>
  </div>
  <div class="version-actions">
    <button
      class="button"
      onclick={async () => {
        try {
          await copy(refreshImageSlug(image).then(() => new URL(url, location.origin).href));
          toast('Version link copied');
        } catch (e) {
          toast((e as Error).message);
        }
      }}
    >
      <Icon name="copy" />Copy link
    </button>
    <a class="button" href={url + (url.includes('?') ? '&' : '?') + 'download=true'} download>
      <Icon name="download" />Download
    </a>
    {#if selected}<button class="button danger" disabled={busy} onclick={() => (confirm = true)}>
        <Icon name="trash" />Delete version
      </button>{/if}
  </div>
  {#if confirm && selected}<div class="version-confirm" role="alert">
      <p>Delete this version permanently? Any links to it will stop working.</p>
      <button class="button danger" disabled={busy} onclick={remove}>
        {busy ? 'Deleting…' : 'Permanently delete version'}
      </button><button class="button ghost" disabled={busy} onclick={() => (confirm = false)}>
        Keep version
      </button>
    </div>{/if}
</Modal>

<style>
  .version-layout {
    display: grid;
    grid-template-columns: 230px minmax(0, 1fr);
    gap: 24px;
    margin: 24px 0;
  }
  nav {
    max-height: 420px;
    overflow: auto;
  }
  nav button {
    display: flex;
    gap: 12px;
    align-items: center;
    width: 100%;
    padding: 12px;
    text-align: left;
    border: 1px solid transparent;
    border-radius: 9px;
    font-size: 12px;
  }
  nav button.active {
    background: var(--accent-soft);
    border-color: var(--accent-ink, var(--accent));
  }
  nav small {
    display: block;
    color: var(--muted);
    font-size: 10px;
    margin-top: 6px;
  }
  nav p {
    font-size: 12px;
    color: var(--muted);
    line-height: 1.6;
    padding: 8px;
  }
  .version-preview {
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: var(--surface);
    border-radius: 12px;
    padding: 16px;
  }
  .version-preview img {
    max-width: 100%;
    max-height: 400px;
    object-fit: contain;
  }
  .version-preview p {
    font-size: 11px;
    color: var(--muted);
  }
  .version-actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .version-confirm {
    margin-top: 18px;
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: 10px;
    font-size: 13px;
  }
  .version-confirm p {
    margin-top: 0;
  }
  @media (max-width: 600px) {
    .version-layout {
      grid-template-columns: 1fr;
      gap: 12px;
    }
    nav {
      max-height: 150px;
    }
    .version-preview img {
      max-height: 280px;
    }
  }
</style>
