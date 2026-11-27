<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount, untrack } from 'svelte';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import { api, copy } from './types';
  let {
    kind,
    id,
    name,
    cover = '',
    close,
    toast
  }: {
    kind: string;
    id: string;
    name: string;
    cover?: string;
    close: () => void;
    toast: (s: string) => void;
  } = $props();
  let chosenCover = $state(untrack(() => cover));
  let choices = $state<{ id: string; title: string }[]>([]);
  onMount(async () => {
    try {
      choices = (await api<{ images: { id: string; title: string }[] }>('/images?limit=100'))
        .images;
    } catch (e) {
      toast((e as Error).message);
    }
  });
  let title = $state('');
  let description = $state('');
  let password = $state('');
  let alias = $state('');
  let expires = $state('');
  let busy = $state(false);
  let error = $state('');
  let url = $state('');
  async function save() {
    busy = true;
    error = '';
    try {
      const result = await api<{ url: string }>('/albums', 'POST', {
        folder_id: kind === 'folders' ? id : null,
        collection_id: kind === 'collections' ? id : null,
        title: title.trim() || name,
        description,
        password,
        alias,
        cover_image: chosenCover || null,
        expires_hours: expires ? Number(expires) : null
      });
      url = result.url;
      toast('Album published');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<Modal
  title={url ? 'An album to remember' : 'Share an album'}
  subtitle={name}
  close={() => {
    if (!busy) close();
  }}
>
  {#if url}<div class="album-created">
      <Icon name="collections" size={44} />
      <p>Your album is ready. Changes to its folder or collection appear automatically.</p>
      <label>Album link<input readonly value={url} /></label><button
        class="button primary full"
        onclick={async () => {
          try {
            await copy(url);
            toast('Album link copied');
          } catch {
            toast('Select and copy the album link.');
          }
        }}
      >
        <Icon name="copy" />Copy album link
      </button><a class="button full" href={url} target="_blank" rel="noopener">
        Open album
      </a><button class="text-button" onclick={close}>Done</button>
    </div>
  {:else}<form
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <label>Album title<input maxlength="120" placeholder={name} bind:value={title} /></label>
      <label>
        Description<textarea maxlength="2000" rows="3" bind:value={description}></textarea>
      </label>
      <label>
        Custom alias<input
          minlength="3"
          maxlength="64"
          placeholder="Generated automatically"
          bind:value={alias}
        />
      </label>
      <label>
        Album cover<select use:customSelect={chosenCover} bind:value={chosenCover}>
          <option value="">
            No cover
          </option>{#if chosenCover && !choices.some((i) => i.id === chosenCover)}<option
              value={chosenCover}
            >
              Current cover
            </option>{/if}{#each choices as image}<option value={image.id}>
              {image.title}
            </option>{/each}
        </select>
      </label>
      <label>
        Album password<input
          type="password"
          minlength="12"
          maxlength="128"
          autocomplete="new-password"
          placeholder="Optional · at least 12 characters"
          bind:value={password}
        />
      </label>
      <label>
        Expires after<select use:customSelect={expires} bind:value={expires}>
          <option value="">Never</option><option value="24">24 hours</option><option value="168">
            7 days
          </option><option value="720">30 days</option>
        </select>
      </label>
      <p class="form-hint">
        Anyone with this link and any required password can view and download every image currently
        in {name}{kind === 'folders' ? ', including nested folders' : ''}. New matching images will
        appear automatically. Retained camera metadata stays private.
      </p>
      {#if error}<p role="alert" class="form-error">{error}</p>{/if}
      <button class="button primary full" disabled={busy}>
        <Icon name={busy ? 'loader' : 'globe'} class={busy ? 'spin' : ''} />{busy
          ? 'Publishing…'
          : 'Publish album'}
      </button>
    </form>{/if}
</Modal>

<style>
  form,
  .album-created {
    display: grid;
    gap: 18px;
  }
  .album-created > p {
    font-size: 13px;
    color: var(--muted);
    line-height: 1.7;
  }
  .album-created > :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .album-created input {
    font-size: 12px;
  }
  .form-hint {
    margin: 0;
  }
</style>
