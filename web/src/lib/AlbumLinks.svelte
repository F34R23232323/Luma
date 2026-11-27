<script lang="ts">
  import { onMount } from 'svelte';
  import { api, copy, date } from './types';
  import Icon from './Icon.svelte';
  type Album = {
    id: string;
    title: string;
    alias: string;
    password_protected: boolean;
    expires_at: string | null;
    revoked_at: string | null;
    created_at: string;
  };
  let { toast }: { toast: (s: string) => void } = $props();
  let albums = $state<Album[]>([]);
  let error = $state('');
  let busy = $state('');
  async function load() {
    try {
      albums = await api<Album[]>('/albums');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(load);
  async function revoke(id: string) {
    busy = id;
    try {
      await api(`/albums/${id}`, 'DELETE');
      await load();
      toast('Album access revoked');
    } catch (e) {
      toast((e as Error).message);
    } finally {
      busy = '';
    }
  }
</script>

<section class="album-links">
  <div class="section-heading">
    <h2>Shared albums</h2>
    <span class="muted">Folders & collections</span>
  </div>
  {#if error}<p role="alert" class="form-error">{error}</p>{/if}
  {#if albums.length}<div class="share-list">
      {#each albums as album}<article class="share-row">
          <Icon name="collections" size={28} />
          <div class="share-row-title">
            <strong>{album.title}</strong><span>
              {album.password_protected ? 'Password protected' : 'Anyone with the link'} · {date(
                album.created_at
              )}
            </span>
          </div>
          <span class="status-pill" class:revoked={!!album.revoked_at}>
            {album.revoked_at
              ? 'Revoked'
              : album.expires_at && new Date(album.expires_at) < new Date()
                ? 'Expired'
                : 'Active'}
          </span>{#if !album.revoked_at}<button
              class="button small"
              onclick={async () => {
                try {
                  await copy(new URL(`/album/${album.alias}`, location.origin).href);
                  toast('Album link copied');
                } catch {
                  toast('Clipboard access was denied');
                }
              }}
            >
              Copy album link
            </button><button
              class="button small"
              disabled={!!busy}
              onclick={() => revoke(album.id)}
            >
              {busy === album.id ? 'Revoking…' : 'Revoke album'}
            </button>{/if}
        </article>{/each}
    </div>{:else}<p class="album-links-empty">
      Share a folder or collection to create a public or password-protected album.
    </p>{/if}
</section>

<style>
  .album-links {
    margin-top: 40px;
  }
  .album-links h2 {
    font-size: 20px;
    letter-spacing: -0.4px;
  }
  .album-links .muted {
    font-size: 11px;
  }
  .album-links-empty {
    padding: 28px;
    border: 1px dashed var(--line);
    border-radius: 12px;
    font-size: 13px;
    color: var(--muted);
  }
</style>
