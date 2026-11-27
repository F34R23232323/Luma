<script lang="ts">
  import Icon from './Icon.svelte';
  import { bytes } from './types';
  import { change, type Report } from './analytics-types';
  let { report }: { report: Report } = $props();
  type Key = 'requests' | 'viewer_visits' | 'downloads' | 'bandwidth' | 'uploads' | 'upload_bytes';
  const labels: Record<Key, string> = {
    requests: 'Image requests',
    viewer_visits: 'Viewer visits',
    downloads: 'Downloads',
    bandwidth: 'Bandwidth',
    uploads: 'Uploads',
    upload_bytes: 'Uploaded bytes'
  };
  let metric = $state<Key>('requests'),
    hover = $state(-1);
  const series = $derived(
    report.history.map((row) => {
      const upload = report.uploads.find(
        (u) => new Date(u.at).getTime() === new Date(row.at).getTime()
      );
      return { ...row, uploads: upload?.uploads || 0, upload_bytes: upload?.bytes || 0 };
    })
  );
  const peak = $derived(Math.max(1, ...series.map((row) => row[metric])));
  const total = $derived(series.reduce((sum, row) => sum + row[metric], 0));
  const format = (value: number) =>
    ['bandwidth', 'upload_bytes'].includes(metric) ? bytes(value) : value.toLocaleString();
  const comparison = $derived(
    metric === 'uploads' || metric === 'upload_bytes'
      ? 'Upload history'
      : change(report.current[metric], report.previous[metric])
  );
  function download() {
    const columns = Object.keys(labels) as Key[];
    const csv = [
      'Time,' + columns.join(','),
      ...series.map((row) => [row.at, ...columns.map((key) => row[key])].join(','))
    ].join('\n');
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([csv], { type: 'text/csv' }));
    link.download = 'luma-analytics.csv';
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }
</script>

<div class="section-heading">
  <div>
    <h3>Traffic over time</h3>
    <p>{format(total)} {labels[metric].toLowerCase()} in this period</p>
  </div>
  <button class="icon-button" aria-label="Export analytics CSV" onclick={download}>
    <Icon name="download" size={17} />
  </button>
</div>
<div class="traffic-controls">
  <div class="segmented">
    {#each Object.entries(labels) as [key, label]}<button
        class:active={metric === key}
        onclick={() => (metric = key as Key)}
      >
        {label}
      </button>{/each}
  </div>
  <small>{comparison}</small>
</div>
<div class="traffic-caption" aria-live="polite">
  {#if series[hover]}{new Date(series[hover].at).toLocaleString()}<strong>
      {format(series[hover][metric])}
    </strong>{:else}Hover or focus a bar to inspect its values.{/if}
</div>
<div class="traffic-plot">
  <div class="plot-labels">
    <span>{format(peak)}</span><span>{format(Math.round(peak / 2))}</span><span>0</span>
  </div>
  <div class="plot-bars">
    {#each series as row, i}<button
        aria-label={`${new Date(row.at).toLocaleString()}: ${format(row[metric])} ${labels[metric]}`}
        onmouseenter={() => (hover = i)}
        onmouseleave={() => (hover = -1)}
        onfocus={() => (hover = i)}
        onblur={() => (hover = -1)}
      >
        <span
          style:height={`${Math.max(0.8, (row[metric] / peak) * 100)}%`}
          class:zero={!row[metric]}
        ></span>
      </button>{/each}
  </div>
</div>
<div class="plot-dates">
  <span>{new Date(report.period.start).toLocaleDateString()}</span><span>
    {report.period.bucket} buckets · UTC
  </span><span>{new Date(report.period.end).toLocaleDateString()}</span>
</div>
<div class="traffic-foot">
  <span>
    <strong>{report.current.automated_requests.toLocaleString()}</strong> automated requests
  </span><span><strong>{report.current.thumbnails.toLocaleString()}</strong> thumbnails</span><span>
    <strong>{report.current.conditional_requests.toLocaleString()}</strong> browser cache checks
  </span>
</div>

<style>
  .section-heading {
    margin-bottom: 20px;
  }
  .section-heading p {
    font-size: 12px;
    color: var(--muted);
    margin: 6px 0 0;
  }
  .traffic-controls {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 15px;
  }
  .traffic-controls small {
    font-size: 11px;
    color: var(--muted);
  }
  .segmented {
    flex-wrap: wrap;
  }
  .segmented button {
    font-size: 11px;
    padding: 7px 9px;
  }
  .traffic-caption {
    height: 42px;
    display: flex;
    align-items: center;
    gap: 14px;
    color: var(--muted);
    font-size: 11px;
  }
  .traffic-caption strong {
    color: var(--text);
  }
  .traffic-plot {
    height: 210px;
    display: flex;
    gap: 12px;
  }
  .plot-labels {
    width: 48px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    color: var(--muted);
    font-size: 10px;
  }
  .plot-bars {
    flex: 1;
    min-width: 0;
    display: flex;
    gap: 4px;
    align-items: end;
    border-bottom: 1px solid var(--border);
    background: repeating-linear-gradient(
      to top,
      transparent,
      transparent calc(50% - 1px),
      var(--border) 50%
    );
  }
  .plot-bars button {
    flex: 1;
    height: 100%;
    min-width: 1px;
    display: flex;
    align-items: end;
    padding: 0;
    border: 0;
    background: transparent;
    cursor: crosshair;
  }
  .plot-bars button > span {
    display: block;
    width: 100%;
    max-width: 50px;
    margin: auto auto 0;
    background: linear-gradient(
      to top,
      color-mix(in srgb, var(--accent) 45%, transparent),
      var(--accent)
    );
    border-radius: 4px 4px 0 0;
    transition: height 0.3s;
  }
  .plot-bars button > span.zero {
    opacity: 0.15;
  }
  .plot-bars button:hover > span,
  .plot-bars button:focus-visible > span {
    filter: brightness(1.3);
  }
  .plot-dates {
    display: flex;
    justify-content: space-between;
    font-size: 10px;
    color: var(--muted);
    margin: 12px 0 20px 60px;
  }
  .traffic-foot {
    display: flex;
    flex-wrap: wrap;
    gap: 20px;
    font-size: 11px;
    color: var(--muted);
    border-top: 1px solid var(--border);
    padding-top: 17px;
  }
  .traffic-foot strong {
    color: var(--text);
    margin-right: 4px;
  }
  @media (max-width: 1000px) {
    .traffic-controls {
      flex-direction: column;
      align-items: start;
    }
    .traffic-plot {
      height: 180px;
    }
    .plot-bars {
      gap: 2px;
    }
    .traffic-foot {
      gap: 10px 16px;
    }
    .plot-dates {
      font-size: 9px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .plot-bars button > span {
      transition: none;
    }
  }
</style>
