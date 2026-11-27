<script lang="ts">
  import { onMount } from 'svelte';
  import { api, relative, type User } from './types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  let {
    user,
    toast,
    preferences
  }: {
    user: User;
    toast: (s: string) => void;
    preferences: (patch: Record<string, unknown>) => Promise<void>;
  } = $props();
  type Notice = {
    id: number;
    kind: string;
    title: string;
    body: string;
    image_id: string | null;
    read_at: string | null;
    created_at: string;
  };
  const choices = [
    ['security', 'Account security', true],
    ['quota', 'Storage warnings', true],
    ['moderation', 'Moderation decisions', true],
    ['integration', 'Integration failures', true],
    ['report', 'Reports to review', true],
    ['upload', 'Upload confirmations', false],
    ['share', 'Sharing activity', false],
    ['share.expired', 'Expired shares', false]
  ] as const;
  let open = $state(false),
    settings = $state(false),
    unread = $state(0),
    rows = $state<Notice[]>([]),
    page = $state(0),
    busy = $state(false),
    error = $state(''),
    prefs = $state<Record<string, boolean>>({});
  async function load() {
    try {
      const r = await api<{ notifications: Notice[]; unread: number }>(
        '/notifications?page=' + page
      );
      rows = r.notifications;
      unread = r.unread;
      error = '';
    } catch (e) {
      if (open) error = (e as Error).message;
    }
  }
  onMount(() => {
    void load();
    const interval = setInterval(() => {
      if (document.visibilityState === 'visible') void load();
    }, 30000);
    return () => clearInterval(interval);
  });
  function show() {
    open = true;
    settings = false;
    page = 0;
    void load();
  }
  function edit() {
    const saved = user.settings.notifications as Record<string, boolean> | undefined;
    prefs = Object.fromEntries(
      choices.map(([key, , enabled]) => [
        key,
        typeof saved?.[key] === 'boolean' ? saved[key] : enabled
      ])
    );
    settings = true;
  }
  async function save() {
    busy = true;
    try {
      await preferences({ notifications: prefs });
      settings = false;
      toast('Notification preferences saved');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function read() {
    try {
      await api('/notifications', 'PATCH');
      await load();
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function remove(id: number) {
    try {
      await api('/notifications/' + id, 'DELETE');
      await load();
    } catch (e) {
      error = (e as Error).message;
    }
  }
</script>

<button
  class="icon-button notification-trigger"
  aria-label={unread ? `Notifications (${unread} unread)` : 'Notifications'}
  onclick={show}
>
  <Icon name="bell" size={18} />{#if unread}<span class="notification-dot"></span>{/if}
</button>
{#if open}<Modal
    title={settings ? 'Notification preferences' : 'Your notifications'}
    subtitle={settings
      ? 'Choose which events belong in your notification centre.'
      : 'Updates from your library, account and integrations.'}
    close={() => (open = false)}
  >
    {#if error}<p class="inline-error" role="alert">
        {error}
      </p>{/if}{#if settings}{#each choices as [key, label]}{#if key !== 'report' || user.permissions.some((p) => p === '*' || p === 'moderate')}<label
            class="notice-preference"
          >
            <span>{label}</span><input type="checkbox" bind:checked={prefs[key]} />
          </label>{/if}{/each}
      <div class="modal-actions">
        <button class="button" onclick={() => (settings = false)}>Back</button><button
          class="button primary"
          disabled={busy}
          onclick={save}
        >
          Save preferences
        </button>
      </div>{:else}<div class="notice-toolbar">
        <button class="button small" disabled={!unread} onclick={read}>Mark all read</button><button
          class="button small"
          onclick={edit}
        >
          <Icon name="sliders" size={14} />Preferences
        </button><button class="icon-button" aria-label="Refresh notifications" onclick={load}>
          <Icon name="refresh" size={16} />
        </button>
      </div>
      {#each rows as notice}<article class="notice" class:unread={!notice.read_at}>
          <span class="notice-icon">
            <Icon
              name={notice.kind === 'security'
                ? 'shield'
                : notice.kind === 'upload'
                  ? 'upload'
                  : notice.kind === 'quota'
                    ? 'storage'
                    : 'bell'}
              size={17}
            />
          </span>
          <div>
            <strong>{notice.title}</strong>
            <p>{notice.body}</p>
            <small>{relative(notice.created_at)}</small>
          </div>
          <button
            class="icon-button"
            aria-label={'Dismiss notification ' + notice.id}
            onclick={() => remove(notice.id)}
          >
            <Icon name="close" size={14} />
          </button>
        </article>{:else}<div class="notice-empty">
          <Icon name="bell" size={32} />
          <h3>All caught up.</h3>
          <p>New activity will appear here when it matches your preferences.</p>
        </div>{/each}
      <div class="modal-actions">
        <button
          class="button small"
          disabled={page === 0}
          onclick={() => {
            page--;
            load();
          }}
        >
          Previous
        </button><span class="form-hint">Page {page + 1}</span><button
          class="button small"
          disabled={rows.length < 50}
          onclick={() => {
            page++;
            load();
          }}
        >
          Next
        </button>
      </div>{/if}
  </Modal>{/if}

<style>
  .notification-trigger {
    position: relative;
  }
  .notification-dot {
    position: absolute;
    right: 6px;
    top: 5px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 2px var(--bg);
  }
  .notice-toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 16px;
  }
  .notice-toolbar > .icon-button {
    margin-left: auto;
  }
  .notice {
    display: flex;
    align-items: start;
    gap: 12px;
    padding: 17px 10px;
    border-bottom: 1px solid var(--line);
  }
  .notice.unread {
    background: color-mix(in srgb, var(--accent) 4%, transparent);
  }
  .notice > div {
    flex: 1;
    min-width: 0;
  }
  .notice strong {
    font-size: 13px;
  }
  .notice p {
    font-size: 12px;
    line-height: 1.7;
    color: var(--muted);
    margin: 5px 0;
    overflow-wrap: anywhere;
  }
  .notice small {
    font-size: 10px;
    color: var(--muted);
  }
  .notice-icon {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    color: var(--accent-ink, var(--accent));
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    border-radius: 10px;
  }
  .notice-preference {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }
  .notice-empty {
    text-align: center;
    padding: 45px 16px;
    color: var(--muted);
  }
  .notice-empty h3 {
    color: var(--text);
    margin-top: 16px;
  }
  .notice-empty p {
    font-size: 12px;
    line-height: 1.7;
  }
</style>
