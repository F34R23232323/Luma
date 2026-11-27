<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import { api, bytes, date, type Folder } from './types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  let { folders, toast }: { folders: Folder[]; toast: (s: string) => void } = $props();
  type Request = {
    id: string;
    title: string;
    description: string;
    folder_id: string | null;
    max_files: number;
    max_file_bytes: number;
    max_total_bytes: number;
    received_files: number;
    received_bytes: number;
    expires_at: string;
    revoked_at: string | null;
  };
  let rows = $state<Request[]>([]),
    creating = $state(false),
    title = $state(''),
    description = $state(''),
    folder = $state(''),
    hours = $state(168),
    files = $state(50),
    megabytes = $state(5),
    budget = $state(100),
    busy = $state(false),
    error = $state(''),
    link = $state(''),
    removing = $state<Request | null>(null);
  onMount(load);
  async function load() {
    try {
      rows = await api('/requests');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function create() {
    busy = true;
    error = '';
    try {
      const result = await api<{ url: string }>('/requests', 'POST', {
        title,
        description,
        folder_id: folder || null,
        expires_hours: hours,
        max_files: files,
        max_file_bytes: Math.round(megabytes * 1024 ** 2),
        max_total_bytes: Math.round(budget * 1024 ** 2)
      });
      link = result.url;
      creating = false;
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function copy(id: string) {
    try {
      link = (await api<{ url: string }>('/requests/' + id + '/link')).url;
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function revoke() {
    if (!removing) return;
    busy = true;
    try {
      await api('/requests/' + removing.id, 'DELETE');
      removing = null;
      await load();
      toast('Upload request revoked');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="page-heading">
  <div class="eyebrow">MAKE ROOM FOR THEIR PERSPECTIVE</div>
  <div class="heading-row">
    <div>
      <h1>Collect something good<span>.</span></h1>
      <p>Invite people to send images straight to a private place in your library.</p>
    </div>
    <button
      class="button primary"
      onclick={() => {
        creating = true;
        title = '';
        description = '';
        error = '';
      }}
    >
      <Icon name="plus" />New upload request
    </button>
  </div>
</div>
{#if error && !creating && !removing}<p class="inline-error" role="alert">{error}</p>{/if}
<div class="request-grid">
  {#each rows as row}<article class="panel request-card">
      <div class="request-title">
        <span><Icon name="cloud" size={21} /></span>
        <div>
          <h3>{row.title}</h3>
          <small>
            {row.folder_id
              ? folders.find((f) => f.id === row.folder_id)?.name || 'Folder'
              : 'Library root'}
          </small>
        </div>
        <span class="status-pill">
          {row.revoked_at
            ? 'Revoked'
            : new Date(row.expires_at) < new Date()
              ? 'Expired'
              : row.received_files >= row.max_files || row.received_bytes >= row.max_total_bytes
                ? 'Full'
                : 'Open'}
        </span>
      </div>
      <p class="description">{row.description || 'A private collection of incoming images.'}</p>
      <div class="request-stats">
        <div>
          <strong>{row.received_files}<small> / {row.max_files}</small></strong><span>
            images received
          </span>
        </div>
        <div>
          <strong>{bytes(row.received_bytes)}</strong><span>of {bytes(row.max_total_bytes)}</span>
        </div>
      </div>
      <div class="progress">
        <i
          style:width={Math.min(
            100,
            100 *
              Math.max(row.received_files / row.max_files, row.received_bytes / row.max_total_bytes)
          ) + '%'}
        ></i>
      </div>
      <p class="form-hint">{bytes(row.max_file_bytes)} per file · Closes {date(row.expires_at)}</p>
      <div class="request-actions">
        <button
          class="button small"
          disabled={!!row.revoked_at || new Date(row.expires_at) < new Date()}
          onclick={() => copy(row.id)}
        >
          <Icon name="link" size={14} />Get collection link
        </button><button
          class="text-button"
          disabled={!!row.revoked_at}
          onclick={() => {
            removing = row;
            error = '';
          }}
        >
          Revoke
        </button>
      </div>
    </article>{:else}<section class="panel request-empty">
      <Icon name="cloud" size={38} />
      <h3>Bring everyone's images together.</h3>
      <p>
        Create a limited collection link for a project, an event or a few useful screenshots.
        Senders never see other uploads.
      </p>
      <button class="button" onclick={() => (creating = true)}>Create your first request</button>
    </section>{/each}
</div>
{#if creating}<Modal
    title="Create an upload request"
    subtitle="Anyone with the complete link can send images. All received images stay private; folder defaults do not change that."
    close={() => (creating = false)}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        create();
      }}
    >
      <label>
        Request title<input
          required
          maxlength="120"
          bind:value={title}
          placeholder="Photos from the weekend"
        />
      </label><label>
        Instructions<textarea
          bind:value={description}
          maxlength="2000"
          rows="3"
          placeholder="Tell your contributors what you're collecting."></textarea>
      </label><label>
        Destination folder<select use:customSelect={folder} bind:value={folder}>
          <option value="">Library root</option>{#each folders as f}<option value={f.id}>
              {f.name}
            </option>{/each}
        </select>
      </label>
      <div class="request-fields">
        <label>
          Maximum images<input type="number" min="1" max="500" required bind:value={files} />
        </label><label>
          Expires in hours<input type="number" min="1" max="720" required bind:value={hours} />
        </label><label>
          MB per file<input
            type="number"
            min="0.1"
            step="0.1"
            max="20"
            required
            bind:value={megabytes}
          />
        </label><label>
          Total MB<input type="number" min="1" max="5120" required bind:value={budget} />
        </label>
      </div>
      <p class="form-hint">
        Your storage quota and instance upload limits also apply. The total budget counts normalized
        stored bytes.
      </p>
      {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
      <div class="modal-actions">
        <button class="button" type="button" onclick={() => (creating = false)}>
          Cancel
        </button><button class="button primary" disabled={busy}>
          {busy ? 'Creating…' : 'Create request'}
        </button>
      </div>
    </form>
  </Modal>{/if}
{#if link}<Modal
    title="Your collection link"
    subtitle="The key after # is required. Keep it with the link; it is sent in a private request header instead of server URL logs."
    close={() => (link = '')}
  >
    <div class="copy-field">
      <input
        aria-label="Collection link"
        readonly
        value={link}
        onclick={(e) => e.currentTarget.select()}
      /><button
        class="icon-button"
        aria-label="Copy collection link"
        onclick={async () => {
          try {
            await navigator.clipboard.writeText(link);
            toast('Collection link copied');
          } catch {
            toast('Select the link to copy it');
          }
        }}
      >
        <Icon name="copy" size={17} />
      </button>
    </div>
    <p class="form-hint">
      Uploads count against your account. Revoking the request stops future uploads and leaves
      received images in your library.
    </p>
    <a class="button" href={link} target="_blank" rel="noopener">
      Open collection page<Icon name="external" size={15} />
    </a>
  </Modal>{/if}
{#if removing}<Modal
    title="Revoke this upload request?"
    subtitle="People with the link will no longer be able to send images. Received images stay in your library."
    close={() => (removing = null)}
  >
    {#if error}<p class="inline-error">{error}</p>{/if}
    <div class="modal-actions">
      <button class="button" onclick={() => (removing = null)}>Cancel</button><button
        class="button danger"
        disabled={busy}
        onclick={revoke}
      >
        Revoke request
      </button>
    </div>
  </Modal>{/if}

<style>
  .request-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 22px;
  }
  .request-card {
    margin: 0;
    min-width: 0;
  }
  .request-title {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .request-title > span:first-child {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--accent-ink, var(--accent));
    flex-shrink: 0;
  }
  .request-title > div {
    flex: 1;
    min-width: 0;
  }
  .request-title h3 {
    font-size: 15px;
    overflow-wrap: anywhere;
  }
  .request-title small {
    font-size: 11px;
    color: var(--muted);
  }
  .description {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.8;
    margin: 20px 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .request-stats {
    display: flex;
    gap: 38px;
    margin: 24px 0 20px;
  }
  .request-stats strong {
    font-size: 23px;
    font-weight: 500;
  }
  .request-stats small {
    font-size: 12px;
    color: var(--muted);
  }
  .request-stats span {
    display: block;
    font-size: 11px;
    color: var(--muted);
    margin-top: 5px;
  }
  .request-actions {
    display: flex;
    gap: 15px;
    align-items: center;
    margin-top: 20px;
  }
  .request-fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 16px;
  }
  .form-hint {
    line-height: 1.8;
    margin-top: 15px;
  }
  .request-empty {
    grid-column: 1/-1;
    text-align: center;
    padding: 60px 25px;
  }
  .request-empty > :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .request-empty h3 {
    margin-top: 20px;
  }
  .request-empty p {
    font-size: 13px;
    color: var(--muted);
    line-height: 1.8;
    max-width: 510px;
    margin: 18px auto 25px;
  }
  @media (max-width: 900px) {
    .request-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 480px) {
    .request-title {
      gap: 9px;
    }
    .request-stats {
      gap: 25px;
    }
  }
</style>
