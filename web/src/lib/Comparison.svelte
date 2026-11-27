<script lang="ts">
  import { onMount } from 'svelte';
  import Modal from './Modal.svelte';
  import { api, bytes, direct, type Media } from './types';
  let { image, close, toast }: { image: Media; close: () => void; toast: (s: string) => void } =
    $props();
  let search = $state('');
  let choices = $state<Media[]>([]);
  let other = $state<Media | null>(null);
  let busy = $state(false);
  async function load() {
    busy = true;
    try {
      choices = (
        await api<{ images: Media[] }>(`/images?limit=20&q=${encodeURIComponent(search)}`)
      ).images.filter((i) => i.id !== image.id);
    } catch (e) {
      toast((e as Error).message);
    } finally {
      busy = false;
    }
  }
  onMount(load);
</script>

<Modal title="A closer look" subtitle="Compare two originals from your library." {close}>
  <form
    class="comparison-search"
    onsubmit={(e) => {
      e.preventDefault();
      load();
    }}
  >
    <input
      aria-label="Find comparison image"
      placeholder="Search your library"
      bind:value={search}
    /><button class="button" disabled={busy}>Search</button>
  </form>
  <div class="comparison-choices">
    {#each choices as item}<button
        aria-label={`Compare with ${item.title}`}
        class:active={other?.id === item.id}
        onclick={() => (other = item)}
      >
        <img src={`/t/${item.id}.webp`} alt="" /><span>{item.title}</span>
      </button>{/each}
  </div>
  {#if !choices.length && !busy}<p class="modal-copy">
      Upload another image or try a different search.
    </p>{/if}
  <div class="comparison-panels">
    {#each [image, other] as item}<div>
        {#if item}<img class="comparison-original" src={direct(item)} alt={item.title} />
          <h3>{item.title}</h3>
          <dl>
            <dt>Dimensions</dt>
            <dd>{item.width} × {item.height}</dd>
            <dt>File size</dt>
            <dd>{bytes(item.size)}</dd>
            <dt>Format</dt>
            <dd>{item.extension.toUpperCase()}</dd>
            <dt>Rating</dt>
            <dd>{item.rating || 'Unrated'}</dd>
          </dl>{:else}<div class="comparison-empty">Choose an image above</div>{/if}
      </div>{/each}
  </div>
</Modal>

<style>
  .comparison-search {
    display: flex;
    gap: 8px;
  }
  .comparison-search input {
    min-width: 0;
  }
  .comparison-choices {
    display: flex;
    gap: 10px;
    overflow: auto;
    padding: 16px 2px;
  }
  .comparison-choices button {
    flex: 0 0 70px;
    font-size: 10px;
    overflow: hidden;
    text-align: left;
  }
  .comparison-choices img {
    width: 70px;
    height: 55px;
    object-fit: cover;
    border-radius: 6px;
  }
  .comparison-choices span {
    display: block;
    margin-top: 5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .comparison-choices .active img {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .comparison-panels {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .comparison-panels > div {
    min-width: 0;
  }
  .comparison-original,
  .comparison-empty {
    width: 100%;
    height: 260px;
    object-fit: contain;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--input);
  }
  .comparison-empty {
    display: grid;
    place-items: center;
    color: var(--faint);
    font-size: 12px;
  }
  .comparison-panels h3 {
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  .comparison-panels dl {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    font-size: 11px;
  }
  .comparison-panels dt {
    color: var(--faint);
  }
  .comparison-panels dd {
    margin: 0;
    text-align: right;
  }
  @media (max-width: 600px) {
    .comparison-original,
    .comparison-empty {
      height: 180px;
    }
    .comparison-panels {
      gap: 10px;
    }
    .comparison-panels dl {
      grid-template-columns: 1fr;
    }
    .comparison-panels dd {
      text-align: left;
    }
  }
</style>
