<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import countries from './world.json';
  let {
    rows,
    selected = '',
    change
  }: {
    rows: { name: string; count: number }[];
    selected?: string;
    change: (code: string) => void;
  } = $props();
  let focus = $state('');
  const counts = $derived(new Map(rows.map((r) => [r.name, r.count])));
  const largest = $derived(Math.max(1, ...rows.map((r) => r.count)));
  const hovered = $derived(countries.find((c) => c.code === (focus || selected)));
  const known = $derived(rows.filter((r) => r.name !== 'ZZ').reduce((sum, r) => sum + r.count, 0));
</script>

<div class="country-map">
  <svg viewBox="0 0 1000 500" role="group" aria-label="Image requests by country">
    <defs>
      <radialGradient id="map-glow">
        <stop stop-color="var(--accent)" stop-opacity=".08" /><stop
          offset="1"
          stop-color="var(--accent)"
          stop-opacity="0"
        />
      </radialGradient>
    </defs>
    <rect width="1000" height="500" rx="16" fill="url(#map-glow)" />
    {#each countries as c}
      <path
        d={c.path}
        class:chosen={selected === c.code}
        style:fill-opacity={counts.get(c.code)
          ? 0.25 + (0.75 * Math.log1p(counts.get(c.code)!)) / Math.log1p(largest)
          : 0.07}
        role="button"
        tabindex={counts.get(c.code) ? 0 : -1}
        aria-label={`${c.name}: ${(counts.get(c.code) || 0).toLocaleString()} requests`}
        aria-pressed={selected === c.code}
        onmouseenter={() => (focus = c.code)}
        onmouseleave={() => (focus = '')}
        onfocus={() => (focus = c.code)}
        onblur={() => (focus = '')}
        onclick={() => {
          if (counts.get(c.code)) change(selected === c.code ? '' : c.code);
        }}
        onkeydown={(event) => {
          if (['Enter', ' '].includes(event.key) && counts.get(c.code)) {
            event.preventDefault();
            change(selected === c.code ? '' : c.code);
          }
        }}
      />
    {/each}
  </svg>
  <div class="map-caption" aria-live="polite">
    <strong>{hovered?.name || 'Around the world'}</strong><span>
      {hovered
        ? `${(counts.get(hovered.code) || 0).toLocaleString()} requests`
        : known
          ? `${known.toLocaleString()} requests with a country estimate`
          : 'Country information is unavailable for this period.'}
    </span>
  </div>
  <div class="map-filter">
    <label>
      Country<select
        use:customSelect={undefined}
        aria-label="Filter analytics by country"
        value={selected}
        onchange={(event) => change(event.currentTarget.value)}
      >
        <option value="">All countries</option>{#each rows as row}<option value={row.name}>
            {row.name === 'ZZ'
              ? 'Unknown country'
              : countries.find((c) => c.code === row.name)?.name || row.name} · {row.count}
          </option>{/each}
      </select>
    </label>{#if selected}<button class="button small" onclick={() => change('')}>
        Clear country
      </button>{/if}<small>
      {(counts.get('ZZ') || 0).toLocaleString()} requests without a country
    </small>
  </div>
</div>

<style>
  svg {
    display: block;
    width: 100%;
    height: auto;
    min-height: 160px;
  }
  path {
    fill: var(--accent);
    stroke: var(--muted);
    stroke-width: 0.6;
    stroke-opacity: 0.25;
    transition:
      fill-opacity 0.2s,
      stroke 0.2s;
    cursor: pointer;
  }
  path:hover,
  path:focus-visible,
  path.chosen {
    fill-opacity: 1 !important;
    stroke: var(--text);
    stroke-opacity: 1;
    stroke-width: 1.4;
    outline: none;
  }
  .map-caption {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    align-items: center;
    padding: 10px 0 20px;
    font-size: 13px;
  }
  .map-caption span,
  .map-filter small {
    color: var(--muted);
    font-size: 12px;
  }
  .map-filter {
    display: flex;
    align-items: end;
    gap: 12px;
    flex-wrap: wrap;
  }
  .map-filter label {
    min-width: 200px;
    font-size: 12px;
  }
  .map-filter small {
    margin-left: auto;
    padding-bottom: 12px;
  }
  .map-filter :is(select, :global(.custom-select-trigger)) {
    margin-top: 7px;
    font-size: 13px;
  }
  @media (max-width: 600px) {
    .map-caption {
      display: block;
    }
    .map-caption span {
      display: block;
      margin-top: 7px;
    }
    .map-filter label {
      flex: 1;
    }
    .map-filter small {
      flex-basis: 100%;
      margin: 0;
    }
  }
</style>
