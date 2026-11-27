<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import { api, bytes, date, relative, type User } from './types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  let { user, toast }: { user: User; toast: (message: string) => void } = $props();
  const can = (permission: string) =>
    user.permissions.includes('*') || user.permissions.includes(permission);
  type Image = {
    id: string;
    title: string;
    owner: string;
    size: number;
    visibility: string;
    blocked: boolean;
    source: string;
    created_at: string;
  };
  type Report = {
    id: string;
    image_id: string | null;
    reason: string;
    status: string;
    resolution: string;
    created_at: string;
  };
  type Job = {
    id: number;
    image_id: string;
    kind: string;
    status: string;
    attempts: number;
    error: string | null;
    created_at: string;
  };
  type Worker = { id: string; seen_at: string; job_id: number | null; healthy: boolean };
  type Token = {
    id: string;
    name: string;
    owner: string;
    scopes: string[];
    rate_limit: number;
    expires_at: string | null;
    revoked_at: string | null;
    last_used_at: string | null;
  };
  type Audit = {
    id: number;
    actor_id: string | null;
    detail: string;
    image_id: string | null;
    created_at: string;
  };
  type Log = {
    id: number;
    component: string;
    level: string;
    message: string;
    job_id: number | null;
    created_at: string;
  };
  type System = {
    database: boolean;
    redis: boolean;
    storage: boolean;
    provider: string;
    cache_files: number;
    cache_bytes: number;
    max_upload_bytes: number;
    analytics_dropped: number;
    totals: { accounts: number; images: number; storage: number; bandwidth_month: number };
    processing: {
      cache_bytes: number;
      cache_days: number;
      concurrency: number;
      timeout_seconds: number;
    };
  };
  const tabs = [
    ['system', 'System', 'admin:storage'],
    ['moderation', 'Moderation', 'moderate'],
    ['jobs', 'Workers & jobs', 'admin:jobs'],
    ['tokens', 'API tokens', 'admin:users'],
    ['logs', 'Audit & logs', 'admin:logs']
  ].filter((row) => can(row[2]));
  let tab = $state(tabs[0]?.[0] || ''),
    busy = $state(false),
    error = $state(''),
    page = $state(0),
    search = $state(''),
    status = $state('');
  let system = $state<System | null>(null),
    images = $state<Image[]>([]),
    reports = $state<Report[]>([]),
    jobs = $state<Job[]>([]),
    workers = $state<Worker[]>([]),
    tokens = $state<Token[]>([]),
    audit = $state<Audit[]>([]),
    logs = $state<Log[]>([]),
    more = $state(false);
  let preview = $state<Image | null>(null),
    action = $state<{
      title: string;
      path: string;
      method: string;
      data: Record<string, unknown>;
      reason?: boolean;
    } | null>(null),
    reason = $state('');
  async function load() {
    busy = true;
    error = '';
    try {
      const q = new URLSearchParams({ page: String(page) });
      if (search) q.set('q', search);
      if (status) q.set('status', status);
      if (tab === 'system') system = await api('/admin/system');
      if (tab === 'moderation') {
        const r = await api<{ images: Image[]; more: boolean }>('/admin/images?' + q);
        images = r.images;
        more = r.more;
        reports = await api('/admin/reports?status=open');
      }
      if (tab === 'jobs') {
        const r = await api<{ jobs: Job[]; workers: Worker[] }>('/admin/jobs?' + q);
        jobs = r.jobs;
        workers = r.workers;
        more = jobs.length === 50;
      }
      if (tab === 'tokens') {
        tokens = await api('/admin/tokens?' + q);
        more = tokens.length === 50;
      }
      if (tab === 'logs') {
        const r = await api<{ audit: Audit[]; application: Log[] }>('/admin/logs?' + q);
        audit = r.audit;
        logs = r.application;
        more = audit.length === 50 || logs.length === 50;
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  onMount(() => {
    if (tab) void load();
  });
  function select(value: string) {
    tab = value;
    page = 0;
    search = '';
    status = '';
    void load();
  }
  function confirm(value: NonNullable<typeof action>) {
    action = value;
    reason = '';
    error = '';
  }
  async function submit() {
    if (!action) return;
    busy = true;
    error = '';
    try {
      await api(action.path, action.method, {
        ...action.data,
        ...(action.reason ? { reason } : {})
      });
      action = null;
      toast('Administrative action completed');
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

{#if tabs.length}<section class="panel operations">
    <div class="section-heading">
      <div>
        <h3>Operations centre</h3>
        <p>Manage the service, review content and trace administrative changes.</p>
      </div>
      <button class="icon-button" aria-label="Refresh operations" disabled={busy} onclick={load}>
        <Icon name="refresh" />
      </button>
    </div>
    <div class="ops-tabs" role="tablist" aria-label="Administration tools">
      {#each tabs as [key, label]}<button
          role="tab"
          aria-selected={tab === key}
          class:active={tab === key}
          onclick={() => select(key)}
        >
          {label}
        </button>{/each}
    </div>
    {#if error && !action}<p class="inline-error" role="alert">{error}</p>{/if}
    {#if tab === 'system' && system}
      <div class="ops-stats">
        {#each [['Accounts', String(system.totals.accounts)], ['Images', String(system.totals.images)], ['Stored originals & versions', bytes(system.totals.storage)], ['Delivery this month', bytes(system.totals.bandwidth_month)]] as [label, value]}<article>
            <span>{label}</span><strong>{value}</strong>
          </article>{/each}
      </div>
      <div class="ops-health">
        {#each [['PostgreSQL', system.database], ['Redis', system.redis], ['Object storage', system.storage]] as [label, ok]}<span
            class="status-pill"
            class:revoked={!ok}
          >
            <Icon name={ok ? 'check' : 'alert'} size={14} />{label}: {ok
              ? 'Connected'
              : 'Unavailable'}
          </span>{/each}
      </div>
      <div class="ops-row">
        <div>
          <strong>Transformation cache</strong><small>
            {system.cache_files} files · {bytes(system.cache_bytes)} of {bytes(
              system.processing.cache_bytes
            )} · {system.processing.cache_days}-day retention
          </small>
        </div>
        <button
          class="button"
          onclick={() =>
            confirm({
              title: 'Clear transformation cache?',
              path: '/admin/cache',
              method: 'DELETE',
              data: {}
            })}
        >
          Clear cache
        </button>
      </div>
      <p class="form-hint">
        Originals are retained. Variants regenerate on demand. Storage provider: {system.provider}.
        Processing concurrency: {system.processing.concurrency}; timeout: {system.processing
          .timeout_seconds}s. Operator upload ceiling: {bytes(system.max_upload_bytes)}.
      </p>
      <p class="form-hint">
        Dropped analytics observations since this API process started: {system.analytics_dropped}.
        Image delivery continues if the analytics queue is full.
      </p>
    {:else if tab === 'moderation'}
      <h4>Open reports</h4>
      {#each reports as r}<article class="report-card">
          <div>
            <strong>Image {r.image_id || 'removed'}</strong><small>{relative(r.created_at)}</small>
          </div>
          <p>{r.reason}</p>
          <div class="ops-actions">
            <button
              class="button small"
              onclick={() =>
                confirm({
                  title: 'Dismiss content report?',
                  path: '/admin/reports/' + r.id,
                  method: 'PATCH',
                  data: { action: 'dismissed' },
                  reason: true
                })}
            >
              Dismiss
            </button><button
              class="button small danger"
              disabled={!r.image_id}
              onclick={() =>
                confirm({
                  title: 'Block reported image?',
                  path: '/admin/reports/' + r.id,
                  method: 'PATCH',
                  data: { action: 'removed' },
                  reason: true
                })}
            >
              Block image
            </button>
          </div>
        </article>{:else}<p class="panel-empty">No reports waiting for review.</p>{/each}
      <h4>All images</h4>
      <form
        class="ops-filter"
        onsubmit={(e) => {
          e.preventDefault();
          page = 0;
          load();
        }}
      >
        <input
          aria-label="Search moderated images"
          placeholder="Search title or image ID…"
          bind:value={search}
        /><select
          use:customSelect={status}
          aria-label="Moderation status"
          bind:value={status}
          onchange={() => {
            page = 0;
            load();
          }}
        >
          <option value="">All images</option><option value="blocked">Blocked images</option>
        </select><button class="button" disabled={busy}>Search</button>
      </form>
      {#each images as im}<div class="ops-row">
          <div>
            <strong>{im.title}</strong><small>
              {im.owner} · {bytes(im.size)} · {im.source} · {im.visibility}
            </small><code>{im.id}</code>
          </div>
          <span class="status-pill" class:revoked={im.blocked}>
            {im.blocked ? 'Blocked' : 'Available'}
          </span>
          <div class="ops-actions">
            <button class="button small" onclick={() => (preview = im)}>Inspect</button><button
              class="button small"
              onclick={() =>
                confirm({
                  title: im.blocked ? 'Release this image?' : 'Block this image?',
                  path: '/admin/images/' + im.id,
                  method: 'PATCH',
                  data: { blocked: !im.blocked },
                  reason: true
                })}
            >
              {im.blocked ? 'Release' : 'Block'}
            </button>
          </div>
        </div>{:else}<p class="panel-empty">No images match these filters.</p>{/each}
    {:else if tab === 'jobs'}
      <h4>Worker heartbeats</h4>
      {#each workers as worker}<div class="ops-row">
          <div>
            <code>{worker.id.slice(0, 8)}</code><small>
              Seen {relative(worker.seen_at)}{worker.job_id ? ' · Job ' + worker.job_id : ''}
            </small>
          </div>
          <span class="status-pill" class:revoked={!worker.healthy}>
            {worker.healthy ? 'Responding' : 'Stale'}
          </span>
        </div>{:else}<p class="inline-error">No worker heartbeat has been recorded.</p>{/each}
      <div class="ops-filter">
        <label>
          Job status<select
            use:customSelect={status}
            aria-label="Processing job status"
            bind:value={status}
            onchange={() => {
              page = 0;
              load();
            }}
          >
            <option value="">
              All statuses
            </option>{#each ['pending', 'running', 'done', 'failed', 'cancelled'] as state}<option
                value={state}
              >
                {state}
              </option>{/each}
          </select>
        </label>
      </div>
      {#each jobs as job}<div class="ops-row">
          <div>
            <strong>Job {job.id} · {job.kind}</strong><small>
              {job.attempts} attempts · {date(job.created_at)} · {job.image_id}
            </small>{#if job.error}<p class="job-error">{job.error}</p>{/if}
          </div>
          <span class="status-pill" class:revoked={job.status === 'failed'}>
            {job.status}
          </span>{#if ['pending', 'failed', 'cancelled'].includes(job.status)}<button
              class="button small"
              onclick={() =>
                confirm({
                  title: job.status === 'pending' ? 'Cancel queued job?' : 'Retry processing job?',
                  path: '/admin/jobs/' + job.id,
                  method: 'POST',
                  data: { action: job.status === 'pending' ? 'cancel' : 'retry' }
                })}
            >
              {job.status === 'pending' ? 'Cancel' : 'Retry'}
            </button>{/if}
        </div>{:else}<p class="panel-empty">No jobs match this status.</p>{/each}
    {:else if tab === 'tokens'}
      <p class="form-hint">
        Token secrets are never displayed. Revocation takes effect on the next request. Delegated
        account managers can revoke regular accounts' tokens.
      </p>
      {#each tokens as token}<div class="ops-row">
          <div>
            <strong>{token.name} · {token.owner}</strong><small>
              {token.scopes.join(' · ')}
            </small><small>
              {token.rate_limit}/minute · {token.expires_at
                ? 'Expires ' + date(token.expires_at)
                : 'No expiry'} · {token.last_used_at
                ? 'Last used ' + relative(token.last_used_at)
                : 'Never used'}
            </small>
          </div>
          {#if token.revoked_at}<span class="status-pill revoked">Revoked</span>{:else}<button
              class="button small"
              onclick={() =>
                confirm({
                  title: 'Revoke this API token?',
                  path: '/admin/tokens/' + token.id,
                  method: 'DELETE',
                  data: {}
                })}
            >
              Revoke
            </button>{/if}
        </div>{:else}<p class="panel-empty">No personal API tokens.</p>{/each}
    {:else if tab === 'logs'}
      <form
        class="ops-filter"
        onsubmit={(e) => {
          e.preventDefault();
          page = 0;
          load();
        }}
      >
        <input
          aria-label="Search audit log"
          placeholder="Search audit events…"
          bind:value={search}
        /><button class="button" disabled={busy}>Search</button>
      </form>
      <h4>Audit trail</h4>
      <p class="form-hint">
        Retained for 365 days, including after an account is deleted. Actor IDs identify the account
        responsible.
      </p>
      {#each audit as entry}<div class="ops-row">
          <div>
            <strong>{entry.detail}</strong><small>
              {date(entry.created_at)} · Actor {entry.actor_id || 'system'}{entry.image_id
                ? ' · Image ' + entry.image_id
                : ''}
            </small>
          </div>
        </div>{:else}<p class="panel-empty">No audit events match.</p>{/each}
      <h4>Application events</h4>
      <p class="form-hint">
        Sanitized worker lifecycle and processing failures from the last 30 days. Detailed process
        diagnostics remain in container logs.
      </p>
      {#each logs as entry}<div class="ops-row">
          <div>
            <strong>{entry.message}</strong><small>
              {date(entry.created_at)} · {entry.component}{entry.job_id
                ? ' · Job ' + entry.job_id
                : ''}
            </small>
          </div>
          <span class="status-pill" class:revoked={entry.level === 'error'}>{entry.level}</span>
        </div>{:else}<p class="panel-empty">No operational events recorded.</p>{/each}
    {/if}
    {#if tab !== 'system'}<div class="ops-pagination">
        <button
          class="button small"
          disabled={busy || page === 0}
          onclick={() => {
            page--;
            load();
          }}
        >
          Previous
        </button><span>Page {page + 1}</span><button
          class="button small"
          disabled={busy || !more}
          onclick={() => {
            page++;
            load();
          }}
        >
          Next
        </button>
      </div>{/if}
  </section>{/if}
{#if preview}<Modal
    title={preview.title}
    subtitle="This private moderation inspection is recorded in the audit trail."
    close={() => (preview = null)}
  >
    <img
      class="moderation-preview"
      src={'/api/v1/admin/images/' + preview.id + '/preview'}
      alt={preview.title}
    />
    <p class="form-hint">
      Owner: {preview.owner} · {preview.visibility} · {preview.blocked
        ? 'Blocked from normal delivery'
        : 'Currently available under its sharing rules'}
    </p>
  </Modal>{/if}
{#if action}<Modal
    title={action.title}
    subtitle="This administrative action is recorded in the audit trail."
    close={() => {
      if (!busy) action = null;
    }}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      {#if action.reason}<label>
          Reason<textarea required minlength="5" maxlength="2000" rows="4" bind:value={reason}
          ></textarea>
        </label>{/if}{#if error}<p class="inline-error" role="alert">{error}</p>{/if}
      <div class="modal-actions">
        <button class="button" type="button" disabled={busy} onclick={() => (action = null)}>
          Cancel
        </button><button class="button primary" disabled={busy}>
          {busy ? 'Applying…' : 'Confirm action'}
        </button>
      </div>
    </form>
  </Modal>{/if}

<style>
  .ops-tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin: 24px 0;
  }
  .ops-tabs button {
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px 14px;
    font: inherit;
    font-size: 12px;
    background: var(--surface);
    color: var(--muted);
    cursor: pointer;
  }
  .ops-tabs button.active {
    color: var(--accent-ink, var(--accent));
    background: color-mix(in srgb, var(--accent) 10%, var(--surface));
    border-color: color-mix(in srgb, var(--accent) 40%, var(--border));
  }
  .ops-stats {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px;
  }
  .ops-stats article {
    padding: 16px;
    background: var(--surface);
    border-radius: 12px;
  }
  .ops-stats span {
    font-size: 11px;
    color: var(--muted);
  }
  .ops-stats strong {
    display: block;
    font-size: 24px;
    margin-top: 12px;
  }
  .ops-health {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin: 20px 0;
  }
  .ops-row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 17px 0;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
  }
  .ops-row > div:first-child {
    flex: 1;
    min-width: 0;
  }
  .ops-row strong,
  .ops-row small,
  .report-card small {
    display: block;
    overflow-wrap: anywhere;
  }
  .ops-row small,
  .report-card small {
    color: var(--muted);
    font-size: 11px;
    line-height: 1.7;
    margin-top: 4px;
  }
  .ops-row code {
    font-size: 10px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .ops-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .ops-filter {
    display: flex;
    gap: 10px;
    margin: 20px 0;
  }
  .ops-filter input {
    flex: 1;
    min-width: 100px;
  }
  .ops-filter :is(select, :global(.custom-select-trigger)) {
    width: auto;
    max-width: 200px;
  }
  .ops-filter label {
    max-width: 240px;
    font-size: 12px;
  }
  .ops-pagination {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 12px;
    margin-top: 22px;
    font-size: 12px;
    color: var(--muted);
  }
  .report-card {
    padding: 18px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    margin: 12px 0;
  }
  .report-card p {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 13px;
    line-height: 1.6;
  }
  .moderation-preview {
    display: block;
    max-width: 100%;
    max-height: 65vh;
    margin: auto;
    object-fit: contain;
  }
  .job-error {
    font-size: 12px;
    color: var(--danger);
    overflow-wrap: anywhere;
  }
  .operations h4 {
    margin-top: 26px;
  }
  .operations .form-hint {
    line-height: 1.7;
  }
  @media (max-width: 700px) {
    .ops-stats {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .ops-row {
      flex-wrap: wrap;
    }
    .ops-row > div:first-child {
      flex: 1 1 100%;
    }
    .ops-filter {
      flex-wrap: wrap;
    }
    .ops-filter input {
      flex-basis: 100%;
    }
    .ops-tabs button {
      padding: 9px 10px;
    }
    .ops-stats article {
      padding: 12px;
    }
    .ops-stats strong {
      font-size: 22px;
    }
  }
</style>
