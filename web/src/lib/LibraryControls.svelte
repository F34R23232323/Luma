<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import { api } from './types';
  export type Filters = {
    tag: string;
    pinned: boolean;
    duplicates: boolean;
    rating: number | null;
    min_size: number | null;
    max_size: number | null;
    min_width: number | null;
    max_width: number | null;
    min_height: number | null;
    max_height: number | null;
    after: string;
    before: string;
    color: string;
    similar: string;
  };
  let {
    value = $bindable(),
    current,
    layout,
    apply,
    toast
  }: {
    value: Filters;
    current: Record<string, unknown>;
    layout: string;
    apply: (q: Record<string, unknown>, layout: string) => void;
    toast: (s: string) => void;
  } = $props();
  type Saved = { id: string; name: string; query: Record<string, unknown>; layout: string };
  type Tag = { name: string; color: string; count: number };
  let saved = $state<Saved[]>([]);
  let tags = $state<Tag[]>([]);
  let mode = $state('');
  let name = $state('');
  let color = $state('#b7a1ff');
  let previous = $state<string | null>(null);
  let error = $state('');
  let busy = $state(false);
  let remove = $state('');
  async function load() {
    try {
      [saved, tags] = await Promise.all([api<Saved[]>('/searches'), api<Tag[]>('/tags')]);
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(load);
  async function save() {
    busy = true;
    error = '';
    try {
      if (mode === 'views') {
        await api('/searches', 'POST', { name, query: current, layout });
        toast('View saved');
      } else {
        await api('/tags', 'POST', { name, color, previous });
        toast('Tag saved');
      }
      name = '';
      previous = null;
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  function number(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    return input.value === '' ? null : input.valueAsNumber;
  }
</script>

<div class="advanced-library">
  <div class="advanced-heading">
    <span>Find exactly what you need</span><button
      class="text-button"
      onclick={() => {
        mode = 'views';
        name = '';
        error = '';
        load();
      }}
    >
      <Icon name="collections" size={14} />Saved views <span>{saved.length}</span>
    </button><button
      class="text-button"
      onclick={() => {
        mode = 'tags';
        name = '';
        previous = null;
        error = '';
        load();
      }}
    >
      <Icon name="tag" size={14} />Manage tags
    </button>
  </div>
  <div class="advanced-fields">
    <label>
      Tag<select use:customSelect={value.tag} bind:value={value.tag}>
        <option value="">All tags</option>{#each tags as tag}<option value={tag.name}>
            {tag.name} ({tag.count})
          </option>{/each}
      </select>
    </label>
    <label>
      Minimum rating<select use:customSelect={value.rating} bind:value={value.rating}>
        <option value={null}>Any rating</option>{#each [1, 2, 3, 4, 5] as n}<option value={n}>
            {n} stars
          </option>{/each}
      </select>
    </label>
    <label>Uploaded from<input type="date" bind:value={value.after} /></label><label>
      Uploaded through<input type="date" bind:value={value.before} />
    </label>
    <label>
      Min width<input
        type="number"
        min="1"
        max="16384"
        placeholder="Any"
        bind:value={value.min_width}
      />
    </label><label>
      Max width<input
        type="number"
        min="1"
        max="16384"
        placeholder="Any"
        bind:value={value.max_width}
      />
    </label>
    <label>
      Min height<input
        type="number"
        min="1"
        max="16384"
        placeholder="Any"
        bind:value={value.min_height}
      />
    </label><label>
      Max height<input
        type="number"
        min="1"
        max="16384"
        placeholder="Any"
        bind:value={value.max_height}
      />
    </label>
    <label>
      Min file size (KB)<input
        type="number"
        min="0"
        step="1"
        placeholder="Any"
        value={value.min_size === null ? '' : value.min_size / 1024}
        oninput={(e) => {
          const n = number(e);
          value.min_size = n === null ? null : Math.round(n * 1024);
        }}
      />
    </label>
    <label>
      Max file size (KB)<input
        type="number"
        min="0"
        step="1"
        placeholder="Any"
        value={value.max_size === null ? '' : value.max_size / 1024}
        oninput={(e) => {
          const n = number(e);
          value.max_size = n === null ? null : Math.round(n * 1024);
        }}
      />
    </label>
    <label>
      Image colour
      <div class="color-filter">
        <input
          type="color"
          aria-label="Find image colour"
          value={value.color || '#b7a1ff'}
          oninput={(e) => (value.color = e.currentTarget.value)}
        /><button class="text-button" onclick={() => (value.color = '')}>
          {value.color ? 'Clear' : 'Any colour'}
        </button>
      </div>
    </label>
    <div class="filter-checks">
      <label><input type="checkbox" bind:checked={value.pinned} />Pinned only</label><label>
        <input type="checkbox" bind:checked={value.duplicates} />Exact duplicates
      </label>
    </div>
  </div>
  {#if value.similar}<p class="similar-note">
      <Icon name="image" size={14} />Showing visually similar images<button
        class="text-button"
        onclick={() => (value.similar = '')}
      >
        Clear similarity filter
      </button>
    </p>{/if}
</div>
{#if mode}<Modal
    title={mode === 'views' ? 'Your favourite views' : 'A place for every tag'}
    subtitle={mode === 'views'
      ? 'Save this search, its filters and gallery layout.'
      : 'Use / to organize nested tags, such as work/design.'}
    close={() => (mode = '')}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <div class="save-fields">
        <label>
          {mode === 'views' ? 'View name' : 'Tag name'}<input
            required
            maxlength={mode === 'views' ? 80 : 40}
            bind:value={name}
            placeholder={mode === 'views' ? 'Recent screenshots' : 'work/design'}
          />
        </label>{#if mode === 'tags'}<label>
            Colour<input type="color" bind:value={color} />
          </label>{/if}<button class="button primary" disabled={busy}>
          Save {mode === 'views' ? 'view' : 'tag'}
        </button>
      </div>
      {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
    </form>
    <div class="saved-rows">
      {#if mode === 'views'}{#each saved as item}<div>
            <button
              class="saved-name"
              onclick={() => {
                apply(item.query, item.layout);
                mode = '';
              }}
            >
              <Icon name="collections" size={16} /><span>
                {item.name}<small>{item.layout}</small>
              </span>
            </button><button
              class="icon-button"
              aria-label={`Remove saved view ${item.name}`}
              onclick={async () => {
                await api(`/searches/${item.id}`, 'DELETE');
                await load();
              }}
            >
              <Icon name="close" size={15} />
            </button>
          </div>{/each}{#if !saved.length}<p class="form-hint">
            No saved views yet. Your current filters are ready to save.
          </p>{/if}
      {:else}{#each tags as tag}<div>
            <button
              class="saved-name"
              onclick={() => {
                name = tag.name;
                previous = tag.name;
                color = tag.color;
              }}
            >
              <i style:background={tag.color}></i><span>
                {tag.name}<small>{tag.count} images</small>
              </span>
            </button><button
              class="text-button"
              onclick={() => {
                value.tag = tag.name;
                mode = '';
              }}
            >
              Filter
            </button><button
              class="icon-button"
              aria-label={`Remove tag ${tag.name}`}
              onclick={() => (remove = tag.name)}
            >
              <Icon name="trash" size={15} />
            </button>
          </div>{/each}{/if}
    </div>
  </Modal>{/if}
{#if remove}<Modal title="Remove this tag?" close={() => (remove = '')}>
    <p class="modal-copy">
      “{remove}” and its nested tags will be removed from your images. The images stay in your
      library.
    </p>
    <div class="modal-actions">
      <button class="button" onclick={() => (remove = '')}>Cancel</button><button
        class="button danger"
        onclick={async () => {
          await api('/tags', 'DELETE', { name: remove });
          remove = '';
          await load();
        }}
      >
        Remove tag
      </button>
    </div>
  </Modal>{/if}

<style>
  .advanced-library {
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 18px 20px;
    margin-bottom: 20px;
    background: var(--surface);
  }
  .advanced-heading {
    display: flex;
    align-items: center;
    gap: 20px;
    margin-bottom: 18px;
  }
  .advanced-heading > span {
    font-size: 12px;
    color: var(--muted);
    margin-right: auto;
  }
  .advanced-heading button {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }
  .advanced-fields {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 14px;
  }
  .advanced-fields label {
    font-size: 11px;
    margin: 0;
  }
  .advanced-fields input,
  .advanced-fields :is(select, :global(.custom-select-trigger)) {
    height: 36px;
    min-width: 0;
    font-size: 12px;
    margin-top: 7px;
  }
  .color-filter {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .color-filter input {
    padding: 3px;
    width: 42px;
  }
  .filter-checks {
    display: flex;
    flex-direction: column;
    gap: 8px;
    justify-content: center;
  }
  .filter-checks label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .filter-checks input {
    width: 15px;
    height: 15px;
    margin: 0;
  }
  .similar-note {
    display: flex;
    gap: 10px;
    font-size: 12px;
    align-items: center;
  }
  .save-fields {
    display: flex;
    gap: 12px;
    align-items: end;
  }
  .save-fields label:first-child {
    flex: 1;
  }
  .save-fields label {
    margin: 0;
  }
  .save-fields input[type='color'] {
    width: 44px;
    padding: 4px;
  }
  .saved-rows {
    max-height: 380px;
    overflow: auto;
    margin-top: 20px;
  }
  .saved-rows > div {
    display: flex;
    gap: 12px;
    border-top: 1px solid var(--line-soft);
    padding: 12px 0;
    align-items: center;
  }
  .saved-name {
    display: flex;
    gap: 12px;
    align-items: center;
    flex: 1;
    background: none;
    color: var(--text);
    border: 0;
    text-align: left;
    font-size: 13px;
  }
  .saved-name small {
    display: block;
    margin-top: 5px;
    color: var(--faint);
    font-size: 11px;
  }
  .saved-name i {
    width: 12px;
    height: 12px;
    border-radius: 4px;
  }
  @media (max-width: 800px) {
    .advanced-fields {
      grid-template-columns: repeat(2, 1fr);
    }
    .advanced-heading {
      flex-wrap: wrap;
      gap: 12px;
    }
    .advanced-heading > span {
      width: 100%;
    }
  }
  @media (max-width: 450px) {
    .save-fields {
      flex-wrap: wrap;
    }
    .save-fields label:first-child {
      min-width: 70%;
    }
  }
</style>
