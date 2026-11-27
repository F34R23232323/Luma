<script lang="ts">
  import Brand from '#lib/Brand.svelte';
  import BrandFooter from '#lib/BrandFooter.svelte';
  import { onMount } from 'svelte';
  import { api } from '#lib/types.ts';
  import Icon from '#lib/Icon.svelte';
  type Image = {
    id: string;
    title: string;
    extension: string;
    width: number;
    height: number;
    author: string;
    tags: string[];
  };
  let images = $state<Image[]>([]),
    query = $state(''),
    page = $state(0),
    busy = $state(true),
    error = $state('');
  onMount(load);
  async function load() {
    busy = true;
    error = '';
    try {
      images = (
        await api<{ images: Image[] }>(
          '/public/explore?' + new URLSearchParams({ q: query, page: String(page) })
        )
      ).images;
    } catch (e) {
      images = [];
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<svelte:head>
  <title>Explore · Luma</title><meta
    name="description"
    content="Images deliberately shared with this community."
  />
</svelte:head>
<main class="explore-shell">
  <header>
    <a class="brand" href="/"><Brand /></a><a class="button small" href="/">
      Your workspace<Icon name="right" size={15} />
    </a>
  </header>
  <section class="explore-intro">
    <div class="eyebrow">AN OPEN WINDOW</div>
    <h1>A world worth sharing<span>.</span></h1>
    <p>Images their creators chose to share with this community.</p>
  </section>
  <form
    class="explore-search"
    onsubmit={(e) => {
      e.preventDefault();
      page = 0;
      load();
    }}
  >
    <Icon name="search" /><input
      aria-label="Search public images"
      bind:value={query}
      maxlength="200"
      placeholder="Find a title or tag…"
    /><button class="button" disabled={busy}>Search</button>
  </form>
  {#if error}<section class="explore-empty">
      <Icon name="lock" size={34} />
      <h2>Explore is unavailable.</h2>
      <p>{error}</p>
      <a class="button" href="/">Return to your workspace</a>
    </section>{:else if busy}<p class="form-hint" role="status">
      Finding the next view…
    </p>{:else if !images.length}<section class="explore-empty">
      <Icon name="image" size={36} />
      <h2>A little quiet here.</h2>
      <p>
        {query
          ? 'No public images match your search.'
          : 'Public images appear here when their owners opt in to Explore.'}
      </p>
    </section>{:else}<div class="explore-grid">
      {#each images as image}<a href={'/view/' + image.id} class="explore-card">
          <div class="explore-photo">
            <img
              src={'/t/' + image.id + '.webp'}
              alt={image.title}
              loading="lazy"
              width={image.width}
              height={image.height}
            /><span><Icon name="external" size={16} /></span>
          </div>
          <h2>{image.title}</h2>
          <p>By {image.author}</p>
        </a>{/each}
    </div>{/if}
  {#if !error && (page > 0 || images.length === 40)}<nav aria-label="Explore pages">
      <button
        class="button"
        disabled={page === 0 || busy}
        onclick={() => {
          page--;
          load();
        }}
      >
        Previous
      </button><span>Page {page + 1}</span><button
        class="button"
        disabled={images.length < 40 || busy}
        onclick={() => {
          page++;
          load();
        }}
      >
        Next
      </button>
    </nav>{/if}
  <BrandFooter />
</main>

<style>
  .explore-shell {
    max-width: 1560px;
    padding: 28px 44px;
    margin: auto;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .brand {
    padding: 0;
  }
  .brand :global(img) {
    width: 28px;
  }
  .explore-intro {
    padding: 65px 0 30px;
  }
  .explore-intro h1 {
    font-size: 44px;
    letter-spacing: -1.5px;
  }
  .explore-intro h1 span {
    color: var(--accent-ink, var(--accent));
  }
  .explore-intro p {
    font-size: 14px;
    color: var(--muted);
    margin-top: 15px;
  }
  .explore-search {
    max-width: 620px;
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 36px;
  }
  .explore-search > :global(svg) {
    color: var(--muted);
    flex-shrink: 0;
  }
  .explore-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 30px 24px;
  }
  .explore-photo {
    height: 260px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 14px;
    overflow: hidden;
    position: relative;
  }
  .explore-photo img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform 0.3s;
  }
  .explore-card:hover img {
    transform: scale(1.025);
  }
  .explore-photo span {
    position: absolute;
    right: 12px;
    bottom: 12px;
    background: #111b;
    padding: 8px;
    border-radius: 8px;
    color: white;
  }
  .explore-card h2 {
    font-size: 14px;
    margin-top: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .explore-card p {
    font-size: 11px;
    color: var(--muted);
    margin-top: 6px;
  }
  .explore-empty {
    text-align: center;
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 65px 24px;
  }
  .explore-empty > :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .explore-empty h2 {
    font-size: 22px;
    margin-top: 20px;
  }
  .explore-empty p {
    font-size: 13px;
    color: var(--muted);
    line-height: 1.8;
    margin: 16px 0 25px;
  }
  nav {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 30px;
    margin: 30px 0;
    font-size: 12px;
    color: var(--muted);
  }
  @media (max-width: 1100px) {
    .explore-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
  @media (max-width: 800px) {
    .explore-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .explore-shell {
      padding: 24px;
    }
    .explore-photo {
      height: 230px;
    }
  }
  @media (max-width: 480px) {
    .explore-intro h1 {
      font-size: 34px;
    }
    .explore-grid {
      grid-template-columns: minmax(0, 1fr);
    }
    .explore-photo {
      height: 340px;
    }
    .explore-intro {
      padding-top: 42px;
    }
    .explore-search {
      gap: 8px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .explore-photo img {
      transition: none;
    }
  }
</style>
