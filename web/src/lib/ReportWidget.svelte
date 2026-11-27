<script lang="ts">
  import Icon from './Icon.svelte';
  import CountryMap from './CountryMap.svelte';
  import { bytes, relative, type User, type Page } from './types';
  import { change, type Report, type ReportImage, type Breakdown } from './analytics-types';
  let {
    kind,
    data,
    user,
    navigate,
    openImage,
    focusImage,
    countryChanged
  }: {
    kind: string;
    data: Report;
    user: User;
    navigate: (page: Page) => void;
    openImage: (id: string) => void;
    focusImage: (id: string) => void;
    countryChanged: (country: string) => void;
  } = $props();
  let audience = $state('referrers');
  let ranking = $state('requests');
  const ranked = $derived(ranking === 'visits' ? data.most_viewed : data.popular);
  const storageMax = $derived(Math.max(1, ...data.storage_history.map((p) => p.bytes)));
  const storagePoints = $derived(
    data.storage_history
      .map(
        (p, i) =>
          `${data.storage_history.length === 1 ? 250 : 10 + (i / (data.storage_history.length - 1)) * 480},${95 - (p.bytes / storageMax) * 80}`
      )
      .join(' ')
  );
  const audienceRows = $derived(data.distributions[audience] || []);
  function percent(rows: Breakdown[], row: Breakdown, field: 'count' | 'size' = 'count') {
    return ((row[field] || 0) / Math.max(1, ...rows.map((r) => r[field] || 0))) * 100;
  }
  const own = (item: ReportImage) => item.owner_id === user.id && !!item.extension;
</script>

{#if kind === 'overview'}
  <div class="overview-section-heading">
    <h4>Library now</h4>
    <span>Current inventory</span>
  </div>
  <div class="overview-grid inventory-grid">
    <article>
      <div><span>Images in library</span><Icon name="image" size={18} /></div>
      <strong>{data.inventory.images.toLocaleString()}</strong>
      <small>{data.inventory.folders} folders · {data.inventory.collections} collections</small>
    </article>
    <article>
      <div><span>Storage used</span><Icon name="storage" size={18} /></div>
      <strong>{bytes(data.inventory.storage)}</strong>
      <small>
        {bytes(Math.max(0, data.inventory.quota - data.inventory.storage))} remaining of {bytes(
          data.inventory.quota
        )}
      </small>
    </article>
  </div>
  <p class="widget-note">
    Uploads: {data.inventory.today} today · {data.inventory.week} in the last 7 days · {data
      .inventory.month} in the last 30 days. Includes images currently in trash.
  </p>
  <div class="overview-section-heading traffic-heading">
    <h4>Traffic</h4>
    <span>
      {new Date(data.period.start).toLocaleDateString()} – {new Date(
        data.period.end
      ).toLocaleDateString()}
    </span>
  </div>
  <div class="overview-grid">
    <article>
      <div><span>Image requests</span><Icon name="image" size={18} /></div>
      <strong>{data.current.requests.toLocaleString()}</strong>
      <small>{change(data.current.requests, data.previous.requests)}</small>
    </article>
    <article>
      <div><span>Viewer visits</span><Icon name="eye" size={18} /></div>
      <strong>{data.current.viewer_visits.toLocaleString()}</strong>
      <small>{change(data.current.viewer_visits, data.previous.viewer_visits)}</small>
    </article>
    <article>
      <div><span>Downloads</span><Icon name="download" size={18} /></div>
      <strong>{data.current.downloads.toLocaleString()}</strong>
      <small>{change(data.current.downloads, data.previous.downloads)}</small>
    </article>
    <article>
      <div><span>Bandwidth</span><Icon name="storage" size={18} /></div>
      <strong>{bytes(data.current.bandwidth)}</strong>
      <small>{change(data.current.bandwidth, data.previous.bandwidth)}</small>
    </article>
  </div>
  <p class="widget-note">
    Changes compare with the previous {data.period.days}-day period. Image requests count file
    delivery; viewer visits count image page loads.
  </p>
  <details class="lifetime-counters">
    <summary>Lifetime delivery counters</summary>
    <p class="widget-note">
      {data.inventory.all_time_requests.toLocaleString()} image responses · {data.inventory.all_time_downloads.toLocaleString()}
      download requests. Includes previews and automated clients; these totals use different counting
      rules from period analytics.
    </p>
  </details>
{:else if kind === 'recent'}
  <div class="recent-grid">
    {#each data.recent as item}<button
        disabled={!own(item)}
        onclick={() => openImage(item.id)}
        aria-label={`Open ${item.title}`}
      >
        {#if own(item)}<img src={`/t/${item.id}.webp`} alt="" loading="lazy" />{:else}<div
            class="restricted-thumb"
          >
            <Icon name="image" />
          </div>{/if}<span>{item.title}</span><small>
          {item.created_at ? relative(item.created_at) : ''}
        </small>
      </button>{:else}<p class="panel-empty">Your next upload starts the story.</p>{/each}
  </div>
  <button class="text-button" onclick={() => navigate('library')}>
    Open your library<Icon name="external" size={13} />
  </button>
{:else if kind === 'popular'}
  <div class="segmented audience-tabs">
    <button class:active={ranking === 'requests'} onclick={() => (ranking = 'requests')}>
      Image requests
    </button><button class:active={ranking === 'visits'} onclick={() => (ranking = 'visits')}>
      Viewer visits
    </button>
  </div>
  <div class="ranked-list">
    {#each ranked as item, i}<div>
        <span class="rank">{String(i + 1).padStart(2, '0')}</span><button
          class="rank-title"
          onclick={() => focusImage(item.id)}
        >
          {item.title}<small>{item.visits || 0} viewer visits · {bytes(item.bandwidth || 0)}</small>
        </button><strong>
          {(ranking === 'visits' ? item.visits || 0 : item.requests || 0).toLocaleString()}
        </strong>
      </div>{:else}<p class="panel-empty">Image requests will appear here.</p>{/each}
  </div>
  {#if data.active_folders.length}<details class="folder-activity">
      <summary>Most active folders</summary>{#each data.active_folders as f}<div>
          <span>{f.name}</span><strong>{f.requests}</strong>
        </div>{/each}
    </details>{/if}
{:else if kind === 'audience'}
  <div class="segmented audience-tabs">
    {#each [['referrers', 'Referrers'], ['browsers', 'Browsers'], ['systems', 'Systems'], ['devices', 'Devices']] as [key, title]}<button
        class:active={audience === key}
        onclick={() => (audience = key)}
      >
        {title}
      </button>{/each}
  </div>
  <div class="breakdown">
    {#each audienceRows as row}<div>
        <div><span>{row.name}</span><strong>{row.count.toLocaleString()}</strong></div>
        <div class="progress"><i style:width={`${percent(audienceRows, row)}%`}></i></div>
      </div>{:else}<p class="panel-empty">No audience data in this period.</p>{/each}
  </div>
  <p class="widget-note">
    Referrers contain hostnames only. Automated clients are classified from their browser
    identification.
  </p>
{:else if kind === 'geography'}
  <CountryMap
    rows={data.distributions.countries || []}
    selected={data.scope.country || ''}
    change={countryChanged}
  />
{:else if kind === 'storage'}
  <div class="breakdown">
    {#each data.formats as row}<div>
        <div>
          <span>{row.name}<small>{row.count} images</small></span><strong>
            {bytes(row.size || 0)}
          </strong>
        </div>
        <div class="progress"><i style:width={`${percent(data.formats, row, 'size')}%`}></i></div>
      </div>{:else}<p class="panel-empty">Upload an image to see storage usage.</p>{/each}
  </div>
  {#if data.folder_storage.length}<details class="folder-activity">
      <summary>Storage by folder</summary>{#each data.folder_storage as f}<div>
          <span>{f.name}</span><strong>{bytes(f.size || 0)}</strong>
        </div>{/each}
    </details>{/if}
  {#if data.storage_history.length}<div class="storage-history">
      <h4>Daily storage snapshots</h4>
      <svg viewBox="0 0 500 110" role="img" aria-label="Recorded daily storage usage">
        <polyline
          points={storagePoints}
          fill="none"
          stroke="var(--accent)"
          stroke-width="2"
        />{#each data.storage_history as point, i}<circle
            cx={data.storage_history.length === 1
              ? 250
              : 10 + (i / (data.storage_history.length - 1)) * 480}
            cy={95 - (point.bytes / storageMax) * 80}
            r="3"
            fill="var(--accent)"
          >
            <title>{point.date}: {bytes(point.bytes)}</title>
          </circle>{/each}
      </svg>
      <div>
        <span>{data.storage_history[0].date}</span><strong>
          {bytes(data.storage_history.at(-1)?.bytes || 0)}
        </strong><span>{data.storage_history.at(-1)?.date}</span>
      </div>
      <p class="widget-note">
        {data.storage_history.length} recorded {data.storage_history.length === 1 ? 'day' : 'days'}.
        More history builds over time. No values are estimated before collection began.
      </p>
    </div>{/if}
{:else if kind === 'sources'}
  <div class="breakdown">
    {#each data.sources as row}<div>
        <div><span>{row.name}</span><strong>{row.count.toLocaleString()}</strong></div>
        <div class="progress"><i style:width={`${percent(data.sources, row)}%`}></i></div>
      </div>{:else}<p class="panel-empty">Upload sources appear as your library grows.</p>{/each}
  </div>
  <div class="cache-metrics">
    <div>
      <strong>
        {data.current.cache_hits + data.current.cache_misses
          ? Math.round(
              (data.current.cache_hits / (data.current.cache_hits + data.current.cache_misses)) *
                100
            )
          : 0}%
      </strong><small>Variant cache hit rate</small>
    </div>
    <div><strong>{data.current.transforms}</strong><small>Transformed responses</small></div>
    <div><strong>{data.current.average_ms} ms</strong><small>Average origin response</small></div>
  </div>
{:else if kind === 'shares'}
  <div class="ranked-list">
    {#each data.shares as share}<div>
        <Icon name="link" size={17} />
        <div class="share-title">
          <strong>{share.title}</strong><small>{relative(share.created_at)}</small>
        </div>
        <span class="status-pill" class:revoked={share.revoked}>
          {share.revoked ? 'Revoked' : 'Created'}
        </span>
      </div>{:else}<p class="panel-empty">Shared images will appear here.</p>{/each}
  </div>
  {#if user.permissions.some((p) => p === '*' || p === 'share')}<button
      class="text-button"
      onclick={() => navigate('shares')}
    >
      Manage shared links<Icon name="external" size={13} />
    </button>{/if}
{:else if kind === 'downloads'}
  <div class="ranked-list">
    {#each data.downloads as item}<div>
        <Icon name="download" size={16} /><button
          class="rank-title"
          onclick={() => focusImage(item.image_id)}
        >
          {item.title}<small>{relative(item.created_at)}</small>
        </button><strong>{bytes(item.bytes)}</strong>
      </div>{:else}<p class="panel-empty">Download activity will appear here.</p>{/each}
  </div>
{:else if kind === 'activity'}
  <div class="dashboard-activity">
    {#each data.activity.slice(0, 8) as a}<div>
        <span>
          <Icon
            name={a.kind === 'upload' ? 'upload' : a.kind === 'share' ? 'link' : 'activity'}
            size={15}
          />
        </span>
        <div><strong>{a.detail || a.kind}</strong><small>{relative(a.created_at)}</small></div>
      </div>{:else}<p class="panel-empty">Your activity will appear here.</p>{/each}
  </div>
{/if}

<style>
  .storage-history {
    border-top: 1px solid var(--border);
    margin-top: 20px;
    padding-top: 20px;
  }
  .storage-history h4 {
    font-size: 12px;
  }
  .storage-history svg {
    display: block;
    width: 100%;
    margin-top: 10px;
  }
  .storage-history > div {
    display: flex;
    justify-content: space-between;
    font-size: 10px;
    color: var(--muted);
  }
  .storage-history strong {
    font-weight: 500;
    color: var(--text);
  }
  .overview-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  .overview-grid article {
    min-width: 0;
    background: var(--input);
    border: 1px solid var(--line-soft);
    border-radius: 12px;
    padding: 18px;
  }
  .inventory-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .overview-section-heading {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 12px;
  }
  .overview-section-heading h4 {
    margin: 0;
    font-size: 14px;
  }
  .overview-section-heading span {
    font-size: 12px;
    color: var(--muted);
  }
  .traffic-heading {
    margin-top: 24px;
    padding-top: 20px;
    border-top: 1px solid var(--line);
  }
  .lifetime-counters {
    margin-top: 18px;
    font-size: 13px;
    color: var(--muted);
  }
  .overview-grid article > div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 12px;
    color: var(--muted);
  }
  .overview-grid article > strong {
    display: block;
    font-size: 34px;
    font-weight: 550;
    letter-spacing: -1.5px;
    margin: 15px 0 8px;
  }
  .overview-grid article > small {
    display: block;
    font-size: 12px;
    color: var(--muted);
    line-height: 1.65;
  }
  .recent-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px 12px;
  }
  .recent-grid > .panel-empty {
    grid-column: 1 / -1;
  }
  .recent-grid button {
    min-width: 0;
    text-align: left;
    background: transparent;
    border: 0;
    padding: 0;
    cursor: pointer;
    color: var(--text);
  }
  .recent-grid img,
  .restricted-thumb {
    width: 100%;
    aspect-ratio: 1.15;
    object-fit: cover;
    border-radius: 9px;
    background: var(--surface-hover);
  }
  .restricted-thumb {
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .recent-grid span {
    display: block;
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-top: 8px;
  }
  .recent-grid small {
    display: block;
    font-size: 10px;
    color: var(--muted);
    margin-top: 4px;
  }
  .recent-grid button:disabled {
    cursor: default;
  }
  .ranked-list > div {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
    min-width: 0;
  }
  .ranked-list > div:last-child {
    border: 0;
  }
  .rank {
    font-size: 11px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .rank-title {
    flex: 1;
    min-width: 0;
    text-align: left;
    background: none;
    border: 0;
    color: var(--text);
    cursor: pointer;
    padding: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
  }
  .rank-title small,
  .share-title small {
    display: block;
    font-size: 10px;
    color: var(--muted);
    margin-top: 6px;
  }
  .ranked-list > div > strong {
    font-size: 14px;
  }
  .share-title {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .breakdown > div {
    margin: 18px 0;
  }
  .breakdown > div > div:first-child {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    align-items: center;
    font-size: 12px;
    margin-bottom: 9px;
  }
  .breakdown small {
    color: var(--muted);
    font-size: 10px;
    margin-left: 8px;
  }
  .breakdown .progress {
    height: 5px;
  }
  .breakdown strong {
    font-size: 11px;
    font-weight: 500;
  }
  .audience-tabs {
    width: max-content;
    max-width: 100%;
    flex-wrap: wrap;
  }
  .audience-tabs button {
    font-size: 11px;
  }
  .widget-note {
    font-size: 11px;
    color: var(--muted);
    line-height: 1.65;
    margin-top: 22px;
  }
  .folder-activity {
    margin-top: 20px;
    font-size: 12px;
    color: var(--muted);
  }
  .folder-activity summary {
    cursor: pointer;
    color: var(--accent-ink, var(--accent));
    margin-bottom: 10px;
  }
  .folder-activity > div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 9px 0;
  }
  .folder-activity strong {
    font-weight: 400;
    color: var(--text);
  }
  .cache-metrics {
    display: flex;
    gap: 16px;
    margin-top: 25px;
    padding-top: 20px;
    border-top: 1px solid var(--border);
  }
  .cache-metrics > div {
    flex: 1;
  }
  .cache-metrics strong {
    display: block;
    font-size: 20px;
    font-weight: 500;
    letter-spacing: -0.6px;
  }
  .cache-metrics small {
    display: block;
    margin-top: 6px;
    font-size: 10px;
    color: var(--muted);
  }
  .dashboard-activity > div {
    display: flex;
    gap: 12px;
    margin: 17px 0;
  }
  .dashboard-activity > div > span {
    width: 29px;
    height: 29px;
    border-radius: 9px;
    background: var(--surface-hover);
    display: grid;
    place-items: center;
    flex-shrink: 0;
    color: var(--accent-ink, var(--accent));
  }
  .dashboard-activity strong {
    display: block;
    font-size: 12px;
    font-weight: 450;
    overflow-wrap: anywhere;
  }
  .dashboard-activity small {
    display: block;
    margin-top: 5px;
    font-size: 10px;
    color: var(--muted);
  }
  .text-button {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--accent-ink, var(--accent));
    background: transparent;
    border: 0;
    padding: 0;
    cursor: pointer;
    font-size: 11px;
    margin-top: 20px;
  }
  @media (max-width: 1150px) {
    .overview-grid article > strong {
      font-size: 28px;
    }
    .recent-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .cache-metrics {
      flex-wrap: wrap;
    }
    .cache-metrics > div {
      min-width: 100px;
    }
  }
  @media (max-width: 700px) {
    .overview-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 24px 16px;
    }
    .overview-grid article {
      padding: 14px;
    }
    .overview-grid article > strong {
      font-size: 30px;
    }
    .overview-grid article > small {
      display: block;
    }

    .recent-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .cache-metrics > div {
      min-width: 70px;
    }
    .cache-metrics strong {
      font-size: 18px;
    }
  }
</style>
