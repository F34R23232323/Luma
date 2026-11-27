<script lang="ts">
  import Brand from '#lib/Brand.svelte';
  import BrandFooter from '#lib/BrandFooter.svelte';
  import { invalidateAll } from '$app/navigation';
  import Icon from '#lib/Icon.svelte';
  import Modal from '#lib/Modal.svelte';
  import { bytes } from '#lib/types.ts';
  let { data } = $props();
  let password = $state('');
  let error = $state('');
  let busy = $state(false);
  let active = $state(-1);
  let playing = $state(false);
  const images = $derived(data.images || []);
  const current = $derived(active >= 0 ? images[active] : null);
  function src(id: string, extension = 'webp', thumbnail = false) {
    return `/${thumbnail ? 't' : 'i'}/${id}.${extension}?album=${encodeURIComponent(data.alias)}`;
  }
  function step(delta: number) {
    if (images.length) active = (active + delta + images.length) % images.length;
  }
  $effect(() => {
    if (!playing || active < 0) return;
    const timer = setInterval(() => {
      if (document.visibilityState === 'visible') step(1);
    }, 5000);
    return () => clearInterval(timer);
  });
  async function unlock() {
    busy = true;
    error = '';
    try {
      const r = await fetch(`/api/v1/public/albums/${encodeURIComponent(data.alias)}/unlock`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ password })
      });
      const result = await r.json();
      if (!r.ok) throw new Error(result.error);
      password = '';
      await invalidateAll();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  function keys(e: KeyboardEvent) {
    if (active < 0 || (e.target as HTMLElement).matches('input,textarea,select')) return;
    if (e.key === 'ArrowRight') {
      e.preventDefault();
      step(1);
    }
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      step(-1);
    }
  }
</script>

<svelte:window onkeydown={keys} />
<svelte:head>
  <title>{data.album?.title || 'Protected album'} — Luma</title><meta
    name="robots"
    content="noindex,nofollow"
  />{#if data.album}<meta property="og:title" content={data.album.title} /><meta
      property="og:description"
      content={data.album.description}
    />{#if data.album.cover_image}<meta
        property="og:image"
        content={data.origin + src(data.album.cover_image, 'webp', true)}
      />{/if}{/if}
</svelte:head>
<div class="album-page" inert={active >= 0}>
  <header>
    <a class="brand" href="/"><Brand /></a><span> A collection worth keeping. </span><a
      class="button"
      href="/"
    >
      My workspace
    </a>
  </header>
  {#if data.locked}<main class="album-gate">
      <div class="album-lock"><Icon name="lock" size={38} /></div>
      <h1>A private collection.</h1>
      <p>Enter the album password to take a look.</p>
      <form
        onsubmit={(e) => {
          e.preventDefault();
          unlock();
        }}
      >
        <label>
          Album password<input
            type="password"
            required
            maxlength="128"
            autocomplete="current-password"
            bind:value={password}
          />
        </label>{#if error}<p class="form-error" role="alert">{error}</p>{/if}<button
          class="button primary full"
          disabled={busy}
        >
          {busy ? 'Unlocking…' : 'Open album'}
        </button>
      </form>
    </main>
  {:else if data.album}<main>
      <section class="album-intro" class:with-cover={!!data.album.cover_image}>
        {#if data.album.cover_image}<img
            class="album-cover"
            src={src(data.album.cover_image, 'webp', true)}
            alt=""
          />{/if}
        <div>
          <span class="eyebrow">SHARED ALBUM</span>
          <h1>{data.album.title}</h1>
          {#if data.album.description}<p>{data.album.description}</p>{/if}
        </div>
        <button
          class="button"
          disabled={!images.length}
          onclick={() => {
            active = 0;
            playing = true;
          }}
        >
          <Icon name="play" />Play slideshow
        </button>
      </section>
      <div class="album-grid">
        {#each images as image}<button
            class="album-card"
            onclick={() => {
              active = images.indexOf(image);
              playing = false;
            }}
            aria-label={`Open ${image.title}`}
          >
            <div><img src={src(image.id, 'webp', true)} alt="" loading="lazy" /></div>
            <span>{image.title}</span><small>
              {image.width} × {image.height} · {bytes(image.size)}
            </small>
          </button>{/each}
      </div>
      {#if !images.length}<div class="album-empty">
          <Icon name="image" size={40} />
          <h2>A little space for what’s next.</h2>
          <p>This album has no images on this page.</p>
        </div>{/if}
      <nav class="album-pages" aria-label="Album pages">
        {#if (data.page || 0) > 0}<a class="button" href={`?page=${(data.page || 0) - 1}`}>
            <Icon name="left" />Previous page
          </a>{/if}<span>
          Page {(data.page || 0) + 1} · {images.length}
          {images.length === 1 ? 'image' : 'images'}
        </span>{#if data.has_more}<a class="button" href={`?page=${(data.page || 0) + 1}`}>
            Next page<Icon name="right" />
          </a>{/if}
      </nav>
    </main>{/if}
  <BrandFooter />
</div>
{#if current}<Modal
    title={current.title}
    subtitle={`${current.width} × ${current.height} · ${bytes(current.size)}`}
    close={() => {
      active = -1;
      playing = false;
    }}
    wide
  >
    <div class="album-lightbox">
      <img src={src(current.id, current.extension)} alt={current.title} />
    </div>
    <div class="album-lightbox-actions">
      <button
        class="icon-button"
        aria-label="Previous image"
        disabled={images.length < 2}
        onclick={() => step(-1)}
      >
        <Icon name="left" />
      </button><button
        class="button"
        aria-label={playing ? 'Pause album slideshow' : 'Start album slideshow'}
        onclick={() => (playing = !playing)}
      >
        <Icon name={playing ? 'pause' : 'play'} />{playing ? 'Pause' : 'Slideshow'}
      </button><button
        class="icon-button"
        aria-label="Next image"
        disabled={images.length < 2}
        onclick={() => step(1)}
      >
        <Icon name="right" />
      </button><a
        class="button primary"
        href={src(current.id, current.extension) + '&download=true'}
        download
      >
        <Icon name="download" />Download
      </a>
    </div>
  </Modal>{/if}

<style>
  .album-page {
    min-height: 100vh;
    background: radial-gradient(ellipse at 30% 0%, #b7a1ff07, transparent 60%);
  }
  header {
    height: 90px;
    padding: 0 40px;
    border-bottom: 1px solid var(--line);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  header .brand {
    padding: 0;
  }
  header > span {
    font-size: 12px;
    color: var(--faint);
  }
  header .button {
    font-size: 12px;
  }
  main {
    max-width: 1440px;
    margin: auto;
    padding: 40px;
  }
  .album-intro {
    position: relative;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 30px;
    overflow: hidden;
    border-radius: 16px;
    padding: 28px 0 40px;
    margin-bottom: 30px;
  }
  .album-intro.with-cover {
    padding: 44px;
    min-height: 300px;
    border: 1px solid var(--line);
  }
  .album-cover {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: brightness(0.4);
    z-index: 0;
  }
  .album-intro > div,
  .album-intro > .button {
    position: relative;
    z-index: 1;
  }
  .album-intro h1 {
    font-size: clamp(28px, 4vw, 50px);
    letter-spacing: -1.5px;
    line-height: 1.1;
    margin: 12px 0;
  }
  .album-intro p {
    max-width: 650px;
    white-space: pre-wrap;
    font-size: 14px;
    line-height: 1.8;
    color: var(--muted);
  }
  .album-intro.with-cover p {
    color: #ddd;
  }
  .album-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 28px 20px;
  }
  .album-card {
    text-align: left;
    min-width: 0;
  }
  .album-card > div {
    aspect-ratio: 4/3;
    background: var(--surface);
    overflow: hidden;
    border-radius: 11px;
    border: 1px solid var(--line);
  }
  .album-card img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform 0.3s;
  }
  .album-card:hover img {
    transform: scale(1.025);
  }
  .album-card > span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    margin: 12px 0 5px;
  }
  .album-card small {
    font-size: 10px;
    color: var(--faint);
  }
  .album-pages {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 18px;
    margin: 40px 0;
  }
  .album-pages span {
    font-size: 11px;
    color: var(--muted);
  }
  .album-gate {
    max-width: 440px;
    padding-top: 80px;
  }
  .album-lock {
    width: 90px;
    height: 90px;
    display: grid;
    place-items: center;
    color: var(--accent-ink, var(--accent));
    background: radial-gradient(circle at 25% 20%, #b7a1ff22, transparent);
    border: 1px solid var(--line);
    border-radius: 24px;
    margin-bottom: 30px;
  }
  .album-gate h1 {
    font-size: 30px;
    letter-spacing: -1px;
  }
  .album-gate > p {
    font-size: 13px;
    color: var(--muted);
  }
  .album-gate form {
    display: grid;
    gap: 20px;
    margin-top: 30px;
  }
  .album-empty {
    text-align: center;
    padding: 80px 0;
    color: var(--muted);
  }
  .album-empty h2 {
    font-size: 22px;
  }
  .album-empty p {
    font-size: 13px;
  }
  .album-lightbox {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--surface);
    border-radius: 10px;
    overflow: hidden;
  }
  .album-lightbox img {
    max-width: 100%;
    max-height: 65vh;
    object-fit: contain;
  }
  .album-lightbox-actions {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    margin-top: 18px;
  }
  @media (max-width: 900px) {
    .album-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
  @media (max-width: 600px) {
    header {
      padding: 0 18px;
      height: 76px;
    }
    header > span {
      display: none;
    }
    main {
      padding: 24px 16px;
    }
    .album-intro,
    .album-intro.with-cover {
      flex-direction: column;
      align-items: flex-start;
      gap: 18px;
    }
    .album-intro.with-cover {
      padding: 24px;
      min-height: 250px;
    }
    .album-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 24px 14px;
    }
    .album-gate {
      padding: 55px 24px;
    }
    .album-lightbox-actions {
      gap: 6px;
      flex-wrap: wrap;
    }
    .album-lightbox-actions .button {
      font-size: 12px;
    }
    .album-pages {
      gap: 10px;
    }
    .album-pages .button {
      font-size: 11px;
      padding: 9px;
    }
  }
</style>
