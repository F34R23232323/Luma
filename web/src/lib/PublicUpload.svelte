<script lang="ts">
  import Brand from './Brand.svelte';
  import BrandFooter from './BrandFooter.svelte';
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { bytes, date } from './types';
  let { requestId }: { requestId?: string } = $props();
  type Info = {
    title?: string;
    description?: string;
    max_file_bytes: number;
    max_files?: number;
    received_files?: number;
    received_bytes?: number;
    max_total_bytes?: number;
    expires_at?: string;
    expires_hours?: number;
  };
  type Receipt = {
    id: string;
    url: string;
    viewer_url: string;
    delete_key: string;
    expires_hours: number;
    size: number;
    filename: string;
  };
  let info = $state<Info | null>(null),
    key = $state(''),
    error = $state(''),
    loading = $state(true),
    busy = $state(false),
    rows = $state<
      { name: string; status: string; error?: string; receipt?: Receipt; removed?: boolean }[]
    >([]),
    files = $state<File[]>([]),
    picker = $state<HTMLInputElement>();
  const endpoint = $derived(
    requestId ? '/api/v1/public/requests/' + requestId : '/api/v1/public/guest'
  );
  const headers = (): Record<string, string> => (requestId ? { 'X-Luma-Request-Key': key } : {});
  onMount(() => {
    if (requestId) key = new URLSearchParams(location.hash.slice(1)).get('key') || '';
    void load();
  });
  async function load() {
    loading = true;
    error = '';
    try {
      const r = await fetch(endpoint, { headers: headers(), cache: 'no-store' });
      const result = await r.json();
      if (!r.ok) throw new Error(result.error || 'This upload page is unavailable.');
      info = result;
    } catch (e) {
      info = null;
      error = (e as Error).message;
    } finally {
      loading = false;
    }
  }
  function select(list: FileList | null) {
    if (!list) return;
    if (list.length > (requestId ? 10 : 3)) {
      error = requestId
        ? 'Choose up to ten images at a time.'
        : 'Guest uploads allow three attempts per hour.';
      return;
    }
    files = Array.from(list);
    error = '';
  }
  async function send() {
    if (!info) return;
    busy = true;
    error = '';
    const queue = files;
    files = [];
    for (const file of queue) {
      const row = { name: file.name, status: 'Uploading' };
      rows = [...rows, row];
      const index = rows.length - 1;
      try {
        if (file.size > info.max_file_bytes)
          throw new Error('This file exceeds ' + bytes(info.max_file_bytes) + '.');
        const form = new FormData();
        form.set('file', file);
        const r = await fetch(endpoint, {
          method: 'POST',
          headers: headers(),
          body: form,
          signal: AbortSignal.timeout(120000)
        });
        const result = await r.json();
        if (!r.ok) throw new Error(result.error || 'The upload did not complete.');
        rows[index] = {
          ...rows[index],
          status: requestId ? 'Received privately' : 'Ready to share',
          ...(!requestId ? { receipt: result } : {})
        };
        if (requestId) await load();
      } catch (e) {
        rows[index] = { ...rows[index], status: 'Upload failed', error: (e as Error).message };
      }
    }
    busy = false;
    if (picker) picker.value = '';
  }
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      error = 'Clipboard access was denied. Select the link to copy it.';
    }
  }
  async function remove(index: number) {
    const receipt = rows[index].receipt;
    if (!receipt) return;
    try {
      const r = await fetch('/api/v1/public/guest/' + receipt.id, {
        method: 'DELETE',
        headers: { 'X-Luma-Delete-Key': receipt.delete_key }
      });
      if (!r.ok) throw new Error((await r.json()).error);
      rows[index] = { ...rows[index], status: 'Removed', removed: true };
    } catch (e) {
      error = (e as Error).message;
    }
  }
  function save(receipt: Receipt) {
    const blob = new Blob(
      [JSON.stringify({ created_at: new Date().toISOString(), ...receipt }, null, 2)],
      { type: 'application/json' }
    );
    const url = URL.createObjectURL(blob),
      a = document.createElement('a');
    a.href = url;
    a.download = 'luma-upload-' + receipt.id + '.json';
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<svelte:head>
  <title>{info?.title || (requestId ? 'Send your images' : 'Temporary image upload')} · Luma</title
  ><meta name="robots" content="noindex,nofollow" /><meta name="referrer" content="no-referrer" />
</svelte:head>
<main class="collect-shell">
  <header>
    <a class="brand" href="/"><Brand /></a><a class="text-button" href="/">
      Your workspace<Icon name="right" size={14} />
    </a>
  </header>
  <div class="collection-symbol">
    <Icon name={requestId ? 'folderplus' : 'cloud'} size={32} /><span>
      <Icon name={requestId ? 'lock' : 'clock'} size={13} />
    </span>
  </div>
  <div class="eyebrow">{requestId ? 'A LITTLE SPACE FOR YOUR IMAGES' : 'HERE FOR A MOMENT'}</div>
  <h1>{info?.title || (requestId ? 'Send something good.' : 'Share now. Fade later.')}</h1>
  <p class="collect-description">
    {info?.description ||
      (requestId
        ? 'Send images privately to the person who shared this link.'
        : 'Upload a temporary image without an account. Anyone with its link can view it for 24 hours.')}
  </p>
  {#if loading}<p role="status" class="form-hint">Checking this upload page…</p>{/if}
  {#if error}<div class="inline-error" role="alert">{error}</div>{/if}
  {#if !loading && !info}<section class="unavailable">
      <Icon name="lock" size={26} />
      <h2>
        {requestId ? 'This collection link is unavailable.' : 'Guest uploads are unavailable.'}
      </h2>
      <p>
        {requestId
          ? 'It may have expired, been revoked or lost the key after #. Ask the sender for the complete link.'
          : 'The administrator may have disabled guest uploads.'}
      </p>
      <a class="button" href="/">Go to workspace</a>
    </section>{/if}
  {#if info}<section class="collect-panel">
      <div class="collect-limits">
        <span><Icon name="file" size={15} />{bytes(info.max_file_bytes)} per image</span><span>
          <Icon name={requestId ? 'lock' : 'clock'} size={15} />{requestId
            ? 'Private collection'
            : 'Expires in 24 hours'}
        </span>
      </div>
      {#if requestId}<p class="collect-progress">
          {info.received_files} of {info.max_files} images received · {bytes(
            info.received_bytes || 0
          )} of {bytes(info.max_total_bytes || 0)}
        </p>
        {#if info.expires_at}<p class="form-hint">Open until {date(info.expires_at)}</p>{/if}{/if}
      <input
        class="file-input"
        type="file"
        accept="image/*"
        multiple
        aria-label="Choose images to send"
        bind:this={picker}
        onchange={(e) => select(e.currentTarget.files)}
        disabled={busy}
      />
      <button
        class="collect-drop"
        disabled={busy ||
          (!!requestId &&
            ((info.received_files || 0) >= (info.max_files || 0) ||
              (info.received_bytes || 0) >= (info.max_total_bytes || 0)))}
        onclick={() => picker?.click()}
      >
        <Icon name="upload" size={28} /><strong>Choose your images</strong><span>
          {requestId ? 'Up to ten at a time' : 'Three guest attempts per hour'} · Photos, screenshots,
          a little inspiration
        </span>
      </button>
      {#if files.length}<div class="selected-files">
          {#each files as file}<div>
              <Icon name="image" size={15} /><span>{file.name}</span><small>
                {bytes(file.size)}
              </small>
            </div>{/each}
        </div>
        <button class="button primary full" disabled={busy} onclick={send}>
          Send {files.length}
          {files.length === 1 ? 'image' : 'images'}<Icon name="right" size={16} />
        </button>{/if}
      {#if busy}<p class="upload-status" role="status">
          <Icon name="loader" size={16} />Sending your images. Keep this page open.
        </p>{/if}
      <p class="form-hint">
        {requestId
          ? 'Your uploads go to the request owner. This link never gives access to other collected images.'
          : 'These are unlisted links, accessible to anyone who has them. Keep your deletion receipt to remove an image early; this page does not save it automatically.'}
      </p>
    </section>{/if}
  {#each rows as row, index}<article class="upload-receipt">
      <div>
        <Icon
          name={row.error ? 'error' : row.status === 'Uploading' ? 'loader' : 'check'}
          size={18}
        /><strong>{row.name}</strong><span>{row.status}</span>
      </div>
      {#if row.error}<p class="inline-error">
          {row.error}
        </p>{/if}{#if row.receipt && !row.removed}<label>
          Direct image link<input
            readonly
            value={row.receipt.url}
            onclick={(e) => e.currentTarget.select()}
          />
        </label>
        <div class="receipt-actions">
          <button class="button small" onclick={() => copy(row.receipt!.url)}>Copy link</button><a
            class="button small"
            href={row.receipt.viewer_url}
            target="_blank"
            rel="noopener"
          >
            View image
          </a><button class="button small" onclick={() => save(row.receipt!)}>
            Save deletion receipt
          </button><button class="text-button" onclick={() => remove(index)}>Remove image</button>
        </div>{/if}
    </article>{/each}
  <BrandFooter />
</main>

<style>
  .collect-shell {
    max-width: 740px;
    margin: auto;
    padding: 32px 28px 45px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .brand {
    padding: 0;
  }
  .brand :global(img) {
    width: 28px;
  }
  .collection-symbol {
    position: relative;
    width: 76px;
    height: 76px;
    margin: 68px auto 30px;
    display: grid;
    place-items: center;
    border: 1px solid color-mix(in srgb, var(--accent) 30%, var(--line));
    border-radius: 23px;
    background: linear-gradient(
      140deg,
      color-mix(in srgb, var(--accent) 17%, transparent),
      var(--surface)
    );
    color: var(--accent-ink, var(--accent));
  }
  .collection-symbol span {
    position: absolute;
    right: -7px;
    bottom: 0;
    width: 27px;
    height: 27px;
    display: grid;
    place-items: center;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
  }
  .eyebrow,
  h1,
  .collect-description {
    text-align: center;
  }
  h1 {
    font-size: 34px;
    letter-spacing: -1.2px;
    overflow-wrap: anywhere;
  }
  .eyebrow {
    font-size: 10px;
    margin-bottom: 15px;
  }
  .collect-description {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.9;
    white-space: pre-wrap;
    margin: 18px auto 32px;
    max-width: 550px;
    overflow-wrap: anywhere;
  }
  .collect-panel,
  .upload-receipt,
  .unavailable {
    border: 1px solid var(--line);
    background: var(--surface);
    border-radius: 16px;
    padding: 25px;
    margin: 20px 0;
  }
  .collect-limits {
    display: flex;
    flex-wrap: wrap;
    gap: 15px;
    justify-content: space-between;
    font-size: 11px;
    color: var(--muted);
  }
  .collect-limits span {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .collect-progress {
    font-size: 12px;
    line-height: 1.7;
    margin: 18px 0 0;
  }
  .form-hint {
    line-height: 1.8;
    font-size: 11px;
    margin-top: 16px;
  }
  .collect-drop {
    width: 100%;
    border: 1px dashed color-mix(in srgb, var(--accent) 35%, var(--line));
    padding: 36px 20px;
    display: flex;
    align-items: center;
    flex-direction: column;
    gap: 12px;
    border-radius: 12px;
    margin: 24px 0;
    background: color-mix(in srgb, var(--accent) 3%, transparent);
  }
  .collect-drop > :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .collect-drop strong {
    font-size: 15px;
    font-weight: 500;
  }
  .collect-drop span {
    font-size: 11px;
    line-height: 1.7;
    color: var(--muted);
  }
  .file-input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    overflow: hidden;
  }
  .selected-files > div {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 12px 0;
    font-size: 12px;
  }
  .selected-files > div > span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .selected-files small {
    color: var(--muted);
  }
  .selected-files {
    margin: 10px 0 20px;
  }
  .upload-receipt > div:first-child {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .upload-receipt strong {
    font-size: 12px;
    overflow-wrap: anywhere;
    flex: 1;
  }
  .upload-receipt > div > span {
    font-size: 10px;
    color: var(--muted);
  }
  .upload-receipt label {
    font-size: 11px;
  }
  .receipt-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 12px;
  }
  .upload-status {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 12px;
    color: var(--accent-ink, var(--accent));
  }
  .unavailable {
    text-align: center;
  }
  .unavailable h2 {
    font-size: 20px;
    margin-top: 16px;
  }
  .unavailable p {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.8;
    margin: 15px 0 24px;
  }
  @media (max-width: 480px) {
    .collect-shell {
      padding: 24px 18px;
    }
    .collection-symbol {
      margin-top: 50px;
    }
    h1 {
      font-size: 29px;
    }
    .collect-panel,
    .upload-receipt {
      padding: 20px;
    }
    .collect-limits {
      font-size: 10px;
    }
    .collect-drop {
      padding: 28px 16px;
    }
    header .text-button {
      font-size: 11px;
    }
  }
</style>
