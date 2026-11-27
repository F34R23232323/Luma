<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import Avatar from './Avatar.svelte';
  import Modal from './Modal.svelte';
  import SecuritySettings from './SecuritySettings.svelte';
  import { api, date, relative, type User } from './types';
  let { user, logout, toast }: { user: User; logout: () => void; toast: (s: string) => void } =
    $props();
  let sessions = $state<
    {
      id: string;
      current: boolean;
      label: string;
      trusted: boolean;
      last_used_at: string;
      created_at: string;
      expires_at: string;
    }[]
  >([]);
  let editing = $state(false);
  let device = $state('');
  let deviceName = $state('');
  let trusted = $state(false);
  let current = $state('');
  let password = $state('');
  let error = $state('');
  let busy = $state(false);
  async function load() {
    try {
      sessions = await api<typeof sessions>('/auth/sessions');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  onMount(load);
  async function change() {
    busy = true;
    error = '';
    try {
      await api('/auth/password', 'POST', { current_password: current, new_password: password });
      editing = false;
      password = '';
      current = '';
      toast('Password updated. Other sessions were signed out.');
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function saveDevice() {
    busy = true;
    error = '';
    try {
      await api(`/auth/sessions/${device}`, 'PATCH', {
        label: deviceName,
        trusted,
        password: current
      });
      device = '';
      current = '';
      await load();
      toast('Device updated');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="account-heading">
  <span class="account-avatar large">
    <Avatar name={user.name} image={user.avatar_image} />
  </span>
  <div>
    <h2>{user.name}</h2>
    <p>{user.email}</p>
  </div>
  <span class="status-pill">{user.role}</span>
</div>
<div class="setting-row">
  <div>
    <h4>Your password</h4>
    <p>Keep your account secure with a strong, unique password.</p>
  </div>
  <button
    class="button"
    onclick={() => {
      editing = true;
      error = '';
    }}
  >
    <Icon name="key" />Change password
  </button>
</div>
<div class="setting-row">
  <div>
    <h4>Active sessions</h4>
    <p>
      Name your devices, mark the ones you recognize and revoke old sessions. Trusted devices still
      require two-factor authentication.
    </p>
  </div>
  <button class="button" onclick={logout}><Icon name="logout" />Sign out</button>
</div>
<div class="sessions-list">
  {#each sessions as s}<div>
      <span class="activity-icon"><Icon name="monitor" size={16} /></span>
      <div>
        <strong>
          {s.current ? 'This session · ' : ''}{s.label || 'Signed-in session'}{s.trusted
            ? ' · Trusted'
            : ''}
        </strong><small>
          Active {relative(s.last_used_at)} · Expires {date(s.expires_at)}
        </small>
      </div>
      <button
        class="icon-button"
        aria-label="Edit device"
        onclick={() => {
          device = s.id;
          deviceName = s.label;
          trusted = s.trusted;
          current = '';
          error = '';
        }}
      >
        <Icon name="brush" size={16} />
      </button>
      {#if s.current}<span class="status-pill">Current</span>{:else}<button
          class="text-button danger-text"
          onclick={async () => {
            await api(`/auth/sessions/${s.id}`, 'DELETE');
            await load();
            toast('Session revoked');
          }}
        >
          Revoke
        </button>{/if}
    </div>{/each}
</div>
<SecuritySettings {user} {toast} />
{#if device}<Modal
    title="Recognize this device"
    close={() => {
      device = '';
      current = '';
    }}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        saveDevice();
      }}
    >
      <label>Device name<input required maxlength="160" bind:value={deviceName} /></label>
      <label class="device-trust">
        <input type="checkbox" bind:checked={trusted} /> This is a trusted device
      </label>
      <label>
        Current password<input
          type="password"
          required
          maxlength="128"
          autocomplete="current-password"
          bind:value={current}
        />
      </label>
      {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
      <div class="modal-actions">
        <button
          type="button"
          class="button"
          onclick={() => {
            device = '';
            current = '';
          }}
        >
          Cancel
        </button><button class="button primary" disabled={busy}>Save device</button>
      </div>
    </form>
  </Modal>{/if}
{#if editing}<Modal
    title="A fresh layer of security"
    subtitle="Changing your password signs out all your other sessions."
    close={() => (editing = false)}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        change();
      }}
    >
      <label>
        Current password<input
          type="password"
          required
          maxlength="128"
          bind:value={current}
          autocomplete="current-password"
        />
      </label><label>
        New password<input
          type="password"
          required
          minlength="12"
          maxlength="128"
          bind:value={password}
          autocomplete="new-password"
          placeholder="At least 12 characters"
        />
      </label>{#if error}<div class="inline-error">{error}</div>{/if}
      <div class="modal-actions">
        <button class="button" type="button" onclick={() => (editing = false)}>
          Cancel
        </button><button class="button primary" disabled={busy}>
          {busy ? 'Updating…' : 'Update password'}
        </button>
      </div>
    </form>
  </Modal>{/if}

<style>
  .sessions-list > div {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px 0;
    border-top: 1px solid var(--line-soft);
  }
  .sessions-list > div > div {
    flex: 1;
    min-width: 0;
  }
  .sessions-list strong {
    overflow-wrap: anywhere;
    display: block;
    font-size: 0.875rem;
    font-weight: 450;
  }
  .device-trust {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 18px 0;
  }
  .device-trust input {
    width: 18px;
    height: 18px;
  }
  .sessions-list small {
    display: block;
    font-size: 0.75rem;
    color: var(--faint);
    margin-top: 7px;
    line-height: 1.5;
  }
  .sessions-list .status-pill {
    font-size: 0.6875rem;
  }
  @media (max-width: 600px) {
    .sessions-list small {
      font-size: 0.6875rem;
    }
    .sessions-list strong {
      font-size: 0.8125rem;
    }
  }
</style>
