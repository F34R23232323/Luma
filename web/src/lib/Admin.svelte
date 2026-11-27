<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import Governance from './Governance.svelte';
  import Branding from './Branding.svelte';
  import Domains from './Domains.svelte';
  import Operations from './Operations.svelte';
  import { api, bytes, type User } from './types';
  let { user, toast }: { user: User; toast: (s: string) => void } = $props();
  type Member = {
    id: string;
    name: string;
    email: string;
    role: string;
    quota: number;
    storage: number;
    images: number;
    disabled: boolean;
    approved: boolean;
    email_verified: boolean;
    bandwidth_limit: number;
    daily_upload_limit: number;
  };
  type AdminData = {
    users: Member[];
    jobs: { status: string; count: number }[];
    failed: { id: number; kind: string; attempts: number; error: string }[];
    version: string;
    can_manage_users: boolean;
    can_manage_jobs: boolean;
  };
  let data = $state<AdminData | null>(null);
  let healthy = $state(false);
  let create = $state(false);
  let edit = $state<Member | null>(null);
  let name = $state('');
  let email = $state('');
  let password = $state('');
  let role = $state('user');
  let quota = $state(10);
  let bandwidth = $state(0);
  let dailyUploads = $state(0);
  let disabled = $state(false);
  let approved = $state(true);
  let roles = $state<{ name: string }[]>([]);
  let busy = $state(false);
  let error = $state('');
  async function load() {
    try {
      data = await api<AdminData>('/admin');
      if (data.can_manage_users)
        roles = (await api<{ roles: { name: string }[] }>('/admin/roles')).roles;
      healthy = !!(await api('/health')).status;
    } catch (e) {
      toast((e as Error).message);
    }
  }
  onMount(load);
  async function save() {
    busy = true;
    error = '';
    try {
      if (edit)
        await api(`/admin/users/${edit.id}`, 'PATCH', {
          quota: Math.round(quota * 1024 ** 3),
          disabled,
          approved,
          role,
          bandwidth_limit: Math.round(bandwidth * 1024 ** 3),
          daily_upload_limit: dailyUploads
        });
      else await api('/admin/users', 'POST', { name, email, password, role });
      create = false;
      edit = null;
      password = '';
      toast('Account saved');
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

{#if data}<div class="page-heading">
    <div class="eyebrow">BEHIND THE SCENES</div>
    <div class="heading-row">
      <div>
        <h1>Everything in its place<span>.</span></h1>
        <p>Your deployment at a glance. Luma v{data.version}</p>
      </div>
      {#if data.can_manage_users}<button
          class="button primary"
          onclick={() => {
            create = true;
            error = '';
            name = '';
            email = '';
            password = '';
            role = 'user';
          }}
        >
          <Icon name="plus" />Create account
        </button>{/if}
    </div>
  </div>
  <div class="stat-grid">
    {#each [['users', 'Accounts', data.users.length], ['done', 'Completed jobs', data.jobs.find((j) => j.status === 'done')?.count || 0], ['pending', 'Queued jobs', data.jobs.find((j) => j.status === 'pending')?.count || 0], ['failed', 'Failed jobs', data.jobs.find((j) => j.status === 'failed')?.count || 0]].filter( (row) => (row[0] === 'users' ? data?.can_manage_users : data?.can_manage_jobs) ) as [key, label, value]}<article
        class="stat-card"
      >
        <div>{label}<Icon name={key === 'users' ? 'shield' : 'activity'} /></div>
        <strong>{value}</strong>
      </article>{/each}
  </div>
  {#if data.can_manage_users}<section class="panel">
      <div class="section-heading">
        <h3>Accounts</h3>
        <span class="status-pill">
          {healthy ? 'Database & Redis connected' : 'Check connection'}
        </span>
      </div>
      {#each data.users as u}<div class="admin-user">
          <span class="account-avatar">{u.name[0]}</span>
          <div><strong>{u.name}</strong><small>{u.email}</small></div>
          <span class="status-pill" class:revoked={u.disabled}>
            {u.disabled
              ? 'Suspended'
              : !u.approved
                ? 'Awaiting approval'
                : !u.email_verified
                  ? 'Email unverified'
                  : u.role}
          </span><span>{u.images} images</span><span>
            {bytes(u.storage)} / {bytes(u.quota)}
          </span><button
            class="icon-button"
            aria-label={`Manage ${u.name}`}
            onclick={() => {
              edit = u;
              quota = u.quota / 1024 ** 3;
              bandwidth = u.bandwidth_limit / 1024 ** 3;
              dailyUploads = u.daily_upload_limit;
              disabled = u.disabled;
              approved = u.approved;
              role = u.role;
              error = '';
            }}
          >
            <Icon name="settings" size={16} />
          </button>
        </div>{/each}
    </section>{/if}
  {#if data.can_manage_jobs}<section class="panel admin-jobs">
      <div class="section-heading">
        <h3>Failed processing jobs</h3>
        <button
          class="button small"
          disabled={!data.failed.length}
          onclick={async () => {
            await api('/admin/retry', 'POST');
            await load();
            toast('Failed jobs queued for retry');
          }}
        >
          <Icon name="refresh" size={14} />Retry failed jobs
        </button>
      </div>
      {#each data.failed as j}<div class="job-row">
          <strong>Job {j.id} · {j.kind}</strong><span>{j.attempts} attempts</span>
          <p>{j.error}</p>
        </div>{/each}{#if !data.failed.length}<p class="panel-empty">
          <Icon name="check" />No failed jobs. Looking good.
        </p>{/if}
    </section>{/if}
  <Governance {user} {toast} changed={load} />
  {#if user.permissions.some((p) => p === '*' || p === 'admin:settings')}<Branding {toast} />{/if}
  <Operations {user} {toast} />
  <Domains {user} {toast} />
{:else}<div class="panel-empty">
    <Icon name="loader" class="spin" />Loading system information…
  </div>{/if}
{#if create || edit}<Modal
    title={edit ? 'Manage ' + edit.name : 'Welcome someone to your space'}
    subtitle={edit
      ? 'Changes take effect immediately.'
      : 'Accounts have separate libraries, sessions and storage quotas.'}
    close={() => {
      create = false;
      edit = null;
    }}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      {#if edit}<label>
          Storage quota (GB)<input
            type="number"
            min=".001"
            max="102400"
            step=".001"
            required
            bind:value={quota}
          />
        </label>
        <label>
          Monthly bandwidth (GB)<input
            type="number"
            min="0"
            max="102400"
            step=".001"
            required
            bind:value={bandwidth}
          />
        </label>
        <label>
          Daily upload limit<input
            type="number"
            min="0"
            max="100000"
            step="1"
            required
            bind:value={dailyUploads}
          />
        </label>
        <p class="form-hint">
          Zero inherits the instance limit. Bandwidth counts bytes prepared for image delivery and
          archives, not confirmed client saves.
        </p>
        <label>
          Role<select use:customSelect={role} bind:value={role} disabled={edit.id === user.id}>
            {#each roles.filter((r) => user.role === 'admin' || r.name === 'user') as r}<option
                value={r.name}
              >
                {r.name}
              </option>{/each}
          </select>
        </label>
        <div class="setting-row">
          <div>
            <h4>Account approved</h4>
            <p>Allow this account to sign in after email verification.</p>
          </div>
          <button
            class="toggle"
            type="button"
            role="switch"
            aria-label="Account approved"
            aria-checked={approved}
            class:active={approved}
            disabled={edit.id === user.id}
            onclick={() => (approved = !approved)}
          >
            <span></span>
          </button>
        </div>
        <div class="setting-row">
          <div>
            <h4>Suspend account</h4>
            <p>Signs out sessions and disables all media delivery and uploads.</p>
          </div>
          <button
            class="toggle"
            type="button"
            class:active={disabled}
            disabled={edit.id === user.id}
            role="switch"
            aria-checked={disabled}
            aria-label="Suspend account"
            onclick={() => (disabled = !disabled)}
          >
            <span></span>
          </button>
        </div>{:else}<label>Name<input required maxlength="80" bind:value={name} /></label><label>
          Email<input required type="email" bind:value={email} />
        </label><label>
          Initial password<input
            required
            type="password"
            minlength="12"
            maxlength="128"
            bind:value={password}
            autocomplete="new-password"
          />
        </label><label>
          Role<select use:customSelect={role} bind:value={role}>
            {#each roles.filter((r) => user.role === 'admin' || r.name === 'user') as r}<option
                value={r.name}
              >
                {r.name}
              </option>{/each}
          </select>
        </label>
        <p class="form-hint">
          Share the initial password securely. The user can change it after signing in.
        </p>{/if}{#if error}<div class="inline-error">{error}</div>{/if}
      <div class="modal-actions">
        <button
          class="button"
          type="button"
          onclick={() => {
            create = false;
            edit = null;
          }}
        >
          Cancel
        </button><button class="button primary" disabled={busy}>
          {busy ? 'Saving…' : 'Save account'}
        </button>
      </div>
    </form>
  </Modal>{/if}
