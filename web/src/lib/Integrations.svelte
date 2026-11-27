<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import { api, relative, type User } from './types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  let { user, toast }: { user: User; toast: (s: string) => void } = $props();
  type Hook = {
    id: string;
    name: string;
    hostname: string;
    kind: string;
    events: string[];
    profile_id: string | null;
    enabled: boolean;
    pending: number;
    failed: number;
    dropped: number;
  };
  type Delivery = {
    id: string;
    payload: { event: string; detail: string };
    status: string;
    attempts: number;
    response_code: number | null;
    error: string | null;
    created_at: string;
  };
  const labels: Record<string, string> = {
    upload: 'Image uploaded',
    delete: 'Image deleted',
    'share.created': 'Share created',
    'share.expired': 'Share expired',
    'quota.warning': 'Storage warning',
    moderation: 'Moderation decision'
  };
  let hooks = $state<Hook[]>([]),
    events = $state<string[]>([]),
    profiles = $state<{ id: string; name: string; revoked_at: string | null }[]>([]),
    busy = $state(false),
    error = $state('');
  let creating = $state(false),
    name = $state(''),
    url = $state(''),
    kind = $state('generic'),
    selected = $state<string[]>(['upload']),
    profile = $state(''),
    secret = $state('');
  let history = $state<Hook | null>(null),
    deliveries = $state<Delivery[]>([]),
    page = $state(0),
    confirm = $state<{ hook: Hook; action: 'remove' | 'rotate' } | null>(null);
  async function load() {
    try {
      const r = await api<{ webhooks: Hook[]; events: string[] }>('/webhooks');
      hooks = r.webhooks;
      events = r.events;
      if (user.permissions.some((p) => p === '*' || p === 'upload'))
        profiles = await api('/profiles');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(load);
  async function create() {
    busy = true;
    error = '';
    try {
      const r = await api<{ secret: string }>('/webhooks', 'POST', {
        name,
        url,
        kind,
        events: selected,
        profile_id: profile || null
      });
      url = '';
      secret = r.secret;
      creating = false;
      await load();
      toast('Webhook created');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function enabled(hook: Hook) {
    busy = true;
    try {
      await api('/webhooks/' + hook.id, 'PATCH', { enabled: !hook.enabled });
      await load();
      toast(hook.enabled ? 'Webhook disabled; queued deliveries cancelled' : 'Webhook enabled');
    } catch (e) {
      toast((e as Error).message);
    } finally {
      busy = false;
    }
  }
  async function test(hook: Hook) {
    try {
      await api('/webhooks/' + hook.id + '/test', 'POST');
      toast('Test queued. Check delivery history for the result.');
      history = hook;
      page = 0;
      await loadHistory();
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function loadHistory() {
    if (!history) return;
    try {
      deliveries = await api('/webhooks/' + history.id + '/deliveries?page=' + page);
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function retry(id: string) {
    if (!history) return;
    try {
      await api('/webhooks/' + history.id + '/deliveries/' + id + '/retry', 'POST');
      await loadHistory();
      toast('Delivery queued for retry');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function action() {
    if (!confirm) return;
    busy = true;
    error = '';
    try {
      if (confirm.action === 'remove') await api('/webhooks/' + confirm.hook.id, 'DELETE');
      else
        secret = (await api<{ secret: string }>('/webhooks/' + confirm.hook.id + '/rotate', 'POST'))
          .secret;
      confirm = null;
      await load();
      toast('Webhook updated');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="page-heading">
  <div class="eyebrow">A CONNECTED WORKSPACE</div>
  <div class="heading-row">
    <div>
      <h1>Built for your workflow<span>.</span></h1>
      <p>Send useful events to your tools, with delivery history you can inspect.</p>
    </div>
    <button
      class="button primary"
      onclick={() => {
        creating = true;
        name = '';
        url = '';
        kind = 'generic';
        selected = ['upload'];
        profile = '';
        error = '';
      }}
    >
      <Icon name="plus" />New webhook
    </button>
  </div>
</div>
{#if error && !creating && !confirm}<p class="inline-error" role="alert">{error}</p>{/if}
<div class="hook-grid">
  {#each hooks as hook}<article class="panel hook-card">
      <div class="section-heading">
        <div class="hook-title">
          <span class="hook-icon">
            <Icon name={hook.kind === 'discord' ? 'message' : 'code'} />
          </span>
          <div>
            <h3>{hook.name}</h3>
            <p>{hook.hostname} · {hook.kind === 'discord' ? 'Discord' : 'Signed JSON'}</p>
          </div>
        </div>
        <button
          class="toggle"
          role="switch"
          aria-label={'Enable ' + hook.name}
          aria-checked={hook.enabled}
          class:active={hook.enabled}
          disabled={busy}
          onclick={() => enabled(hook)}
        >
          <span></span>
        </button>
      </div>
      <div class="hook-events">
        {#each hook.events as event}<span class="tag-chip">{labels[event] || event}</span>{/each}
      </div>
      <p class="form-hint">
        {hook.profile_id
          ? 'ShareX profile: ' +
            (profiles.find((p) => p.id === hook.profile_id)?.name || 'Selected profile')
          : 'All upload sources'}
      </p>
      <div class="hook-counts">
        <span><strong>{hook.pending}</strong> queued</span><span>
          <strong>{hook.failed}</strong> failed
        </span>
      </div>
      {#if hook.dropped}<p class="inline-error">
          {hook.dropped} events were skipped because this endpoint's queue was full. Check the receiver
          and retry failed deliveries.
        </p>{/if}
      <div class="hook-actions">
        <button
          class="button small"
          onclick={() => {
            history = hook;
            page = 0;
            loadHistory();
          }}
        >
          Delivery history
        </button><button class="button small" disabled={!hook.enabled} onclick={() => test(hook)}>
          Send test
        </button><button class="text-button" onclick={() => (confirm = { hook, action: 'rotate' })}>
          Rotate secret
        </button><button
          class="icon-button"
          aria-label={'Delete webhook ' + hook.name}
          onclick={() => (confirm = { hook, action: 'remove' })}
        >
          <Icon name="trash" size={16} />
        </button>
      </div>
    </article>{:else}<section class="panel hook-empty">
      <Icon name="link" size={36} />
      <h3>Your next connection starts here.</h3>
      <p>
        Choose a generic HTTPS receiver or a Discord webhook. Events are queued separately from
        uploads, then retried when a receiver is unavailable.
      </p>
      <button
        class="button"
        onclick={() => {
          creating = true;
          error = '';
        }}
      >
        Create a webhook
      </button>
    </section>{/each}
</div>
<section class="panel sdk-panel">
  <div class="section-heading">
    <div>
      <h3>Use the API in your own tools</h3>
      <p>Create a scoped personal token in Account security. Keep it in your environment.</p>
    </div>
    <Icon name="terminal" />
  </div>
  <div class="sdk-links">
    <a class="button primary" href="/api-docs"><Icon name="code" size={16} />Open API explorer</a>
    {#each [['Python', 'luma_client.py'], ['TypeScript', 'luma-client.ts'], ['PowerShell 7', 'upload.ps1'], ['Flameshot', 'flameshot-upload.sh']] as [label, file]}<a
        class="button"
        href={'/sdk/' + file}
        download
      >
        <Icon name="download" size={16} />{label}
      </a>{/each}
  </div>
  <pre>export LUMA_URL="https://your-luma.example"
export LUMA_TOKEN="your-personal-token"
python3 luma_client.py screenshot.png --visibility unlisted</pre>
  <p class="form-hint">
    Use an upload-scoped token. Python and TypeScript clients were exercised against the real API.
    The PowerShell and Flameshot scripts require their respective local applications. Private is the
    default visibility; unlisted URLs can be used by anyone who has the link.
  </p>
</section>
{#if creating}<Modal
    title="Create an outgoing webhook"
    subtitle="Only configure a receiver you trust with image activity. URLs and signing secrets are stored encrypted."
    close={() => {
      if (!busy) {
        creating = false;
        url = '';
      }
    }}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        create();
      }}
    >
      <label>Name<input required maxlength="80" bind:value={name} /></label><label>
        Receiver type<select use:customSelect={kind} bind:value={kind}>
          <option value="generic">Generic · signed JSON</option><option value="discord">
            Discord · message webhook
          </option>
        </select>
      </label><label>
        Endpoint URL<input
          type="password"
          autocomplete="off"
          required
          maxlength="2048"
          bind:value={url}
          placeholder="https://…"
        />
      </label>
      <p class="form-hint">
        HTTPS on port 443. Private addresses and redirects are rejected. The full URL is never shown
        again.
      </p>
      <fieldset>
        <legend>Events</legend>
        <div class="event-options">
          {#each events as event}<label>
              <input type="checkbox" value={event} bind:group={selected} />{labels[event]}
            </label>{/each}
        </div>
      </fieldset>
      <label>
        Source filter<select use:customSelect={profile} bind:value={profile}>
          <option value="">
            All upload sources
          </option>{#each profiles.filter((p) => !p.revoked_at) as p}<option value={p.id}>
              {p.name}
            </option>{/each}
        </select>
      </label>
      <p class="form-hint">
        Profile filters follow images uploaded by that ShareX profile. Payloads contain event
        details and image IDs, without session tokens or share passwords. Discord messages never
        publish private images or ping mentions.
      </p>
      {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
      <div class="modal-actions">
        <button
          class="button"
          type="button"
          onclick={() => {
            creating = false;
            url = '';
          }}
        >
          Cancel
        </button><button class="button primary" disabled={busy || !selected.length}>
          {busy ? 'Creating…' : 'Create webhook'}
        </button>
      </div>
    </form>
  </Modal>{/if}
{#if secret}<Modal
    title="Save your signing secret"
    subtitle="This is the only time it is displayed. Existing queued deliveries use the current secret when sent."
    close={() => (secret = '')}
  >
    <div class="signing-secret">
      <code>{secret}</code><button
        class="button"
        onclick={async () => {
          try {
            await navigator.clipboard.writeText(secret);
            toast('Signing secret copied');
          } catch {
            toast('Clipboard access was denied');
          }
        }}
      >
        Copy secret
      </button>
    </div>
    <p class="form-hint">
      Verify X-Luma-Signature as HMAC-SHA256 over timestamp + "." + the raw request body, using this
      secret's UTF-8 bytes. Reject stale timestamps and deduplicate X-Luma-Delivery IDs. Discord
      does not require a verification setup.
    </p>
    <button class="button primary" onclick={() => (secret = '')}>I saved the secret</button>
  </Modal>{/if}
{#if confirm}<Modal
    title={confirm.action === 'remove' ? 'Delete this webhook?' : 'Rotate the signing secret?'}
    subtitle={confirm.action === 'remove'
      ? 'Its queued deliveries and history will be removed.'
      : 'Update your receiver to accept the new secret. Already dispatched requests cannot be recalled.'}
    close={() => (confirm = null)}
  >
    {#if error}<p class="inline-error">{error}</p>{/if}
    <div class="modal-actions">
      <button class="button" onclick={() => (confirm = null)}>Cancel</button><button
        class="button primary"
        disabled={busy}
        onclick={action}
      >
        Confirm
      </button>
    </div>
  </Modal>{/if}
{#if history}<Modal
    title={'Deliveries · ' + history.name}
    subtitle="At-least-once delivery. Your receiver should deduplicate stable delivery IDs. Responses are never stored."
    close={() => {
      history = null;
      load();
    }}
  >
    <div class="history-toolbar">
      <button class="button small" onclick={loadHistory}>
        <Icon name="refresh" size={14} />Refresh deliveries
      </button><span>Page {page + 1}</span>
    </div>
    {#each deliveries as delivery}<article class="delivery-row">
        <div>
          <strong>{delivery.payload.event}</strong><span
            class="status-pill"
            class:revoked={delivery.status === 'failed'}
          >
            {delivery.status}
          </span>
        </div>
        <small>
          {relative(delivery.created_at)} · {delivery.attempts} attempts{delivery.response_code
            ? ' · HTTP ' + delivery.response_code
            : ''}
        </small><code>{delivery.id}</code>{#if delivery.error}<p>
            {delivery.error}
          </p>{/if}{#if ['failed', 'cancelled'].includes(delivery.status)}<button
            class="button small"
            onclick={() => retry(delivery.id)}
          >
            Retry delivery
          </button>{/if}
      </article>{:else}<p class="panel-empty">
        No deliveries yet. Send a test or trigger a selected event.
      </p>{/each}
    <div class="modal-actions">
      <button
        class="button small"
        disabled={page === 0}
        onclick={() => {
          page--;
          loadHistory();
        }}
      >
        Previous
      </button><button
        class="button small"
        disabled={deliveries.length < 50}
        onclick={() => {
          page++;
          loadHistory();
        }}
      >
        Next
      </button>
    </div>
  </Modal>{/if}

<style>
  .hook-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 20px;
  }
  .hook-card {
    margin: 0;
    min-width: 0;
  }
  .hook-title {
    display: flex;
    gap: 12px;
    align-items: center;
    min-width: 0;
  }
  .hook-title h3 {
    overflow-wrap: anywhere;
  }
  .hook-title p {
    font-size: 11px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .hook-icon {
    width: 40px;
    height: 40px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
    color: var(--accent-ink, var(--accent));
    flex-shrink: 0;
  }
  .hook-events,
  .hook-actions,
  .sdk-links {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .hook-counts {
    display: flex;
    gap: 24px;
    margin: 20px 0;
    font-size: 12px;
    color: var(--muted);
  }
  .hook-counts strong {
    font-size: 20px;
    color: var(--text);
  }
  .hook-empty {
    grid-column: 1/-1;
    text-align: center;
    padding: 50px 24px;
  }
  .hook-empty > :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .hook-empty p {
    max-width: 520px;
    margin: 15px auto 24px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.7;
  }
  .sdk-panel {
    margin-top: 24px;
  }
  .sdk-panel pre {
    padding: 18px;
    margin: 22px 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    overflow: auto;
    font-size: 12px;
    line-height: 1.8;
  }
  .event-options {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .event-options label {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 12px;
  }
  fieldset {
    border: 1px solid var(--line);
    border-radius: 10px;
    margin: 18px 0;
    padding: 16px;
  }
  legend {
    font-size: 12px;
    color: var(--muted);
    padding: 0 6px;
  }
  .signing-secret {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px;
    background: var(--surface);
    border-radius: 10px;
  }
  .signing-secret code {
    overflow-wrap: anywhere;
    min-width: 0;
    font-size: 12px;
  }
  .signing-secret button {
    flex-shrink: 0;
  }
  .history-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 12px;
    color: var(--muted);
  }
  .delivery-row {
    padding: 18px 0;
    border-bottom: 1px solid var(--line);
  }
  .delivery-row > div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
  }
  .delivery-row small,
  .delivery-row code {
    display: block;
    margin-top: 6px;
    font-size: 11px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .delivery-row p {
    font-size: 12px;
    line-height: 1.6;
    color: var(--muted);
  }
  .delivery-row .button {
    margin-top: 10px;
  }
  .form-hint {
    line-height: 1.7;
  }
  @media (max-width: 900px) {
    .hook-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 500px) {
    .signing-secret {
      flex-direction: column;
      align-items: stretch;
    }
    .hook-title {
      gap: 9px;
    }
    .hook-actions {
      gap: 6px;
    }
    .sdk-panel pre {
      font-size: 11px;
    }
  }
</style>
