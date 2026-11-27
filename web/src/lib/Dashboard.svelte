<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import TrafficChart from './TrafficChart.svelte';
  import ReportWidget from './ReportWidget.svelte';
  import { api, type User, type Folder, type Page } from './types';
  import type { Report } from './analytics-types';
  let {
    user,
    folders,
    toast,
    navigate,
    openImage,
    upload,
    preferences,
    dashboard = false
  }: {
    user: User;
    folders: Folder[];
    toast: (message: string) => void;
    navigate: (page: Page, folder?: string) => void;
    openImage: (id: string) => void;
    upload: () => void;
    preferences: (settings: Record<string, unknown>) => Promise<void>;
    dashboard?: boolean;
  } = $props();
  const widgets = [
    ['overview', 'Overview'],
    ['traffic', 'Traffic over time'],
    ['recent', 'Recently uploaded'],
    ['popular', 'Popular images'],
    ['audience', 'Your audience'],
    ['geography', 'Around the world'],
    ['storage', 'Where space goes'],
    ['sources', 'Upload sources'],
    ['shares', 'Recently shared'],
    ['downloads', 'Recent downloads'],
    ['activity', 'Recent activity']
  ] as const;
  let data = $state<Report | null>(null),
    busy = $state(false),
    error = $state('');
  let days = $state('30'),
    bucket = $state('day'),
    folder = $state(''),
    image = $state(''),
    country = $state(''),
    global = $state(false),
    owner = $state(''),
    excludeBots = $state(false);
  let announcements = $state<string[]>([]);
  let owners = $state<{ id: string; name: string }[]>([]);
  let order = $state<string[]>(widgets.map((w) => w[0])),
    hidden = $state<string[]>([]),
    configure = $state(false),
    draftOrder = $state<string[]>([]),
    draftHidden = $state<string[]>([]),
    saving = $state(false);
  const canGlobal = $derived(user.permissions.some((p) => p === '*' || p === 'admin:analytics'));
  const visible = $derived(order.filter((key) => !hidden.includes(key)));
  function label(key: string) {
    return widgets.find((w) => w[0] === key)?.[1] || key;
  }
  let generation = 0;
  async function load() {
    const current = ++generation;
    busy = true;
    error = '';
    const query = new URLSearchParams({
      days,
      bucket,
      global: String(global),
      exclude_bots: String(excludeBots)
    });
    if (folder) query.set('folder', folder);
    if (image) query.set('image', image);
    if (country) query.set('country', country);
    if (global && owner) query.set('owner', owner);
    try {
      const result = await api<Report>('/analytics?' + query);
      if (current === generation) data = result;
    } catch (e) {
      if (current === generation) error = (e as Error).message;
    } finally {
      if (current === generation) busy = false;
    }
  }
  onMount(() => {
    const saved = user.settings.dashboard as { order?: unknown; hidden?: unknown } | undefined;
    const keys = widgets.map((w) => w[0]) as string[];
    if (Array.isArray(saved?.order))
      order = [
        ...new Set([
          ...saved.order.filter((k): k is string => typeof k === 'string' && keys.includes(k)),
          ...keys
        ])
      ];
    if (Array.isArray(saved?.hidden))
      hidden = saved.hidden.filter((k): k is string => typeof k === 'string' && keys.includes(k));
    void load();
    void api<{ announcements: string[] }>('/auth/status')
      .then((r) => (announcements = r.announcements || []))
      .catch(() => {});
    if (user.permissions.some((p) => p === '*' || p === 'admin:users'))
      void api<{ users: { id: string; name: string }[] }>('/admin')
        .then((r) => (owners = r.users))
        .catch(() => {});
  });
  function period() {
    bucket =
      days === '1' ? 'hour' : Number(days) > 90 ? 'month' : Number(days) > 30 ? 'week' : 'day';
    void load();
  }
  function countryChanged(code: string) {
    country = code;
    void load();
  }
  function focusImage(id: string) {
    image = id;
    void load();
    window.scrollTo({
      top: 0,
      behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth'
    });
  }
  function editWidgets() {
    draftOrder = [...order];
    draftHidden = [...hidden];
    configure = true;
  }
  function move(key: string, delta: number) {
    const from = draftOrder.indexOf(key),
      to = Math.max(0, Math.min(draftOrder.length - 1, from + delta));
    const next = [...draftOrder];
    next.splice(from, 1);
    next.splice(to, 0, key);
    draftOrder = next;
  }
  async function save() {
    saving = true;
    try {
      await preferences({ dashboard: { order: draftOrder, hidden: draftHidden } });
      order = [...draftOrder];
      hidden = [...draftHidden];
      configure = false;
      toast('Dashboard layout saved');
    } catch (e) {
      toast((e as Error).message);
    } finally {
      saving = false;
    }
  }
</script>

<div class="page-heading">
  <div class="eyebrow">A LITTLE PERSPECTIVE</div>
  <div class="heading-row">
    <div>
      <h1>{dashboard ? 'Your space, at a glance' : 'Analytics'}<span>.</span></h1>
      <p>Your library, image delivery and viewer activity.</p>
    </div>
    <div class="dashboard-actions">
      <button class="button" onclick={editWidgets}>
        <Icon name="sliders" size={16} />Customize
      </button>{#if user.permissions.some((p) => p === '*' || p === 'upload')}<button
          class="button primary"
          onclick={upload}
        >
          <Icon name="plus" size={17} />Upload images
        </button>{/if}
    </div>
  </div>
</div>
{#each announcements as announcement}<div class="announcement">
    <Icon name="info" size={17} />
    <p>{announcement}</p>
  </div>{/each}
<form
  class="report-filters"
  onsubmit={(event) => {
    event.preventDefault();
    load();
  }}
>
  <label>
    Period<select
      use:customSelect={days}
      aria-label="Analytics date range"
      bind:value={days}
      onchange={period}
    >
      <option value="1">Last 24 hours</option><option value="7">Last 7 days</option><option
        value="30"
      >
        Last 30 days
      </option><option value="90">Last 90 days</option><option value="365">Last year</option>
    </select>
  </label>
  <label>
    Interval<select
      use:customSelect={bucket}
      aria-label="Analytics interval"
      bind:value={bucket}
      onchange={() => load()}
    >
      <option value="hour" disabled={Number(days) > 7}>Hourly</option><option value="day">
        Daily
      </option><option value="week">Weekly</option><option value="month">Monthly</option>
    </select>
  </label>
  <label>
    Folder<select
      use:customSelect={folder}
      aria-label="Analytics folder"
      bind:value={folder}
      onchange={() => {
        image = '';
        load();
      }}
    >
      <option value="">All folders</option>{#each folders as f}<option value={f.id}>
          {f.name}
        </option>{/each}
    </select>
  </label>
  {#if canGlobal}<label>
      Scope<select
        use:customSelect={undefined}
        aria-label="Analytics scope"
        value={global ? 'global' : 'mine'}
        onchange={(event) => {
          global = event.currentTarget.value === 'global';
          owner = '';
          folder = '';
          image = '';
          load();
        }}
      >
        <option value="mine">My library</option><option value="global">Entire instance</option>
      </select>
    </label>{/if}
  {#if global && owners.length}<label>
      Account<select
        use:customSelect={owner}
        aria-label="Analytics account"
        bind:value={owner}
        onchange={() => {
          folder = '';
          image = '';
          load();
        }}
      >
        <option value="">All accounts</option>{#each owners as person}<option value={person.id}>
            {person.name}
          </option>{/each}
      </select>
    </label>{/if}
  <label class="bot-filter">
    <input type="checkbox" bind:checked={excludeBots} onchange={() => load()} />Exclude automated
    traffic
  </label><button class="icon-button" aria-label="Refresh analytics" disabled={busy}>
    <Icon name={busy ? 'loader' : 'refresh'} class={busy ? 'spin' : ''} />
  </button>
</form>
{#if image || country}<div class="scope-tags">
    {#if image}<button
        class="button small"
        onclick={() => {
          image = '';
          load();
        }}
      >
        Image {image.slice(0, 8)}<Icon name="close" size={12} />
      </button>{/if}{#if country}<button class="button small" onclick={() => countryChanged('')}>
        Country {country}<Icon name="close" size={12} />
      </button>{/if}
  </div>{/if}
{#if error}<div class="inline-error" role="alert">
    {error}<button class="button small" onclick={load}>Try again</button>
  </div>{/if}
{#if data}
  {#if !data.collection.enabled}<p class="analytics-note">
      <Icon name="info" size={15} />New analytics collection is disabled. Previously recorded data
      remains visible until retention removes it.
    </p>{/if}
  <div class="dashboard-widgets" aria-busy={busy}>
    {#each visible as widget (widget)}<section
        class="panel dashboard-widget"
        class:wide={['overview', 'traffic'].includes(widget)}
        data-widget={widget}
      >
        {#if widget === 'traffic'}<TrafficChart report={data} />{:else}<div class="section-heading">
            <h3>{label(widget)}</h3>
          </div>
          <ReportWidget
            kind={widget}
            {data}
            {user}
            {navigate}
            {openImage}
            {focusImage}
            {countryChanged}
          />{/if}
      </section>{/each}
  </div>
  {#if !visible.length}<div class="empty-state">
      <Icon name="analytics" size={36} />
      <h3>A little more perspective?</h3>
      <p>Choose the widgets you want to see.</p>
      <button class="button" onclick={editWidgets}>Customize dashboard</button>
    </div>{/if}
  <p class="analytics-note">
    <Icon name="info" size={15} />Requests include previews and automated clients. Viewer visits
    count loaded viewer pages, not verified humans. Viewer-day estimates can combine people on the
    same network and reset daily.
  </p>
  <p class="analytics-note">
    History is retained for {data.collection.retention_days} days.{data.first_recorded_at
      ? ` Available traffic starts ${new Date(data.first_recorded_at).toLocaleDateString()}.`
      : ' Collection has no recorded traffic yet.'} Earlier traffic is not estimated. Library inventory
    is current; country and bot filters apply to delivery metrics.
  </p>
{:else if busy}<div class="panel-empty">
    <Icon name="loader" class="spin" />Gathering your numbers…
  </div>{/if}
{#if configure}<Modal
    title="Make room for what matters"
    subtitle="Drag to reorder, use the arrows, or hide widgets. Your layout follows your account."
    close={() => (configure = false)}
  >
    <div class="widget-editor">
      {#each draftOrder as key, i}<div
          draggable="true"
          ondragstart={(event) => event.dataTransfer?.setData('text/luma-widget', key)}
          ondragover={(event) => event.preventDefault()}
          ondrop={(event) => {
            event.preventDefault();
            const from = event.dataTransfer?.getData('text/luma-widget');
            if (from && draftOrder.includes(from)) move(from, i - draftOrder.indexOf(from));
          }}
          role="group"
          aria-label={label(key)}
        >
          <Icon name="grip" size={16} /><label>
            <input
              type="checkbox"
              checked={!draftHidden.includes(key)}
              onchange={(event) =>
                (draftHidden = event.currentTarget.checked
                  ? draftHidden.filter((k) => k !== key)
                  : [...draftHidden, key])}
            />{label(key)}
          </label><button
            class="icon-button move-up"
            aria-label={`Move ${label(key)} up`}
            disabled={i === 0}
            onclick={() => move(key, -1)}
          >
            <Icon name="down" size={14} />
          </button><button
            class="icon-button"
            aria-label={`Move ${label(key)} down`}
            disabled={i === draftOrder.length - 1}
            onclick={() => move(key, 1)}
          >
            <Icon name="down" size={14} />
          </button>
        </div>{/each}
    </div>
    <div class="widget-editor-actions">
      <button
        class="button"
        onclick={() => {
          draftOrder = widgets.map((w) => w[0]);
          draftHidden = [];
        }}
      >
        Restore defaults
      </button><button class="button primary" disabled={saving} onclick={save}>
        {saving ? 'Saving…' : 'Save layout'}
      </button>
    </div>
  </Modal>{/if}

<style>
  .announcement {
    display: flex;
    gap: 12px;
    align-items: start;
    padding: 16px 20px;
    margin-bottom: 18px;
    background: color-mix(in srgb, var(--accent) 7%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 25%, var(--border));
    border-radius: 12px;
    font-size: 13px;
    line-height: 1.6;
  }
  .announcement p {
    margin: 0;
  }
  .dashboard-actions {
    display: flex;
    gap: 10px;
  }
  .report-filters {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    align-items: end;
    padding: 16px 18px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    margin-bottom: 24px;
  }
  .report-filters label {
    font-size: 13px;
    color: var(--muted);
    min-width: 150px;
    margin-top: 0;
    flex: 1;
  }
  .report-filters :is(select, :global(.custom-select-trigger)) {
    font-size: 14px;
    margin-top: 7px;
    padding: 9px 30px 9px 11px;
  }
  .report-filters .bot-filter {
    display: flex;
    gap: 8px;
    align-items: center;
    flex: 0 0 auto;
    padding-bottom: 10px;
    white-space: nowrap;
  }
  .scope-tags {
    display: flex;
    gap: 8px;
    margin-bottom: 18px;
  }
  .dashboard-widgets {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 22px;
  }
  .dashboard-widget {
    margin: 0;
    min-width: 0;
    padding: 25px;
  }
  .dashboard-widget.wide {
    grid-column: 1/-1;
  }
  .dashboard-widget > .section-heading {
    margin-bottom: 22px;
  }
  .widget-editor > div {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
  }
  .widget-editor label {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
  }
  .widget-editor-actions {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    margin-top: 24px;
  }
  .move-up {
    transform: rotate(180deg);
  }
  .analytics-note {
    font-size: 11px;
    line-height: 1.7;
    align-items: flex-start;
  }
  .inline-error {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  @media (max-width: 1150px) {
    .dashboard-widget {
      padding: 20px;
    }
  }
  @media (max-width: 700px) {
    .dashboard-widgets {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
    .report-filters {
      padding: 14px;
      gap: 12px;
    }
    .report-filters label {
      min-width: 40%;
      flex: 1 1 calc(50% - 12px);
    }
    .report-filters .bot-filter {
      min-width: 0;
      flex: 1 1 calc(100% - 52px);
      font-size: 11px;
      white-space: normal;
    }
    .announcement {
      display: flex;
      gap: 12px;
      align-items: start;
      padding: 16px 20px;
      margin-bottom: 18px;
      background: color-mix(in srgb, var(--accent) 7%, var(--surface));
      border: 1px solid color-mix(in srgb, var(--accent) 25%, var(--border));
      border-radius: 12px;
      font-size: 13px;
      line-height: 1.6;
    }
    .announcement p {
      margin: 0;
    }
    .dashboard-actions {
      margin-top: 8px;
      flex-wrap: wrap;
    }
    .dashboard-widget {
      padding: 18px;
    }
    .report-filters .icon-button {
      margin-left: auto;
    }
  }
</style>
