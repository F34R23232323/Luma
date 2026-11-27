<script lang="ts">
  import Brand from '#lib/Brand.svelte';
  import BrandFooter from '#lib/BrandFooter.svelte';
  import Icon from '#lib/Icon.svelte';
  import StatusArt from '#lib/StatusArt.svelte';
  import ReportImage from '#lib/ReportImage.svelte';
  import Comments from '#lib/Comments.svelte';
  import { invalidateAll } from '$app/navigation';
  import { bytes } from '#lib/types.ts';
  let { data } = $props();
  let copied = $state(false);
  $effect(() => {
    if (data.image && data.src) {
      const query = new URL(data.src, location.origin).search;
      void fetch(`/api/v1/public/${data.image.id}/visit${query}`, { method: 'POST' }).catch(
        () => {}
      );
    }
  });
  let password = $state('');
  let busy = $state(false);
  let unlockError = $state('');
  async function unlock() {
    busy = true;
    unlockError = '';
    try {
      const r = await fetch('/api/v1/public/share/unlock', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ share: data.share, password })
      });
      const result = await r.json();
      if (!r.ok) throw new Error(result.error);
      password = '';
      await invalidateAll();
    } catch (e) {
      unlockError = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(location.href);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      copied = false;
    }
  }
</script>

<svelte:head>
  {#if data.image}
    <title>{data.image.title} — Luma</title><meta
      property="og:title"
      content={data.image.title}
    /><meta property="og:type" content="website" /><meta
      property="og:image"
      content={data.origin + data.src}
    /><meta property="og:image:width" content={String(data.image.width)} /><meta
      property="og:image:height"
      content={String(data.image.height)}
    /><meta name="robots" content="noindex,nofollow" />
  {:else}<title>Protected image — Luma</title><meta name="robots" content="noindex,nofollow" />{/if}
</svelte:head>
{#if data.image}
  <div class="public-view">
    <header>
      <a class="brand" href="/"><Brand /></a><span> Shared with a little care. </span><a
        class="button"
        href="/"
      >
        My workspace
      </a>
    </header>
    <main>
      <div class="public-image"><img src={data.src} alt={data.image.title} /></div>
      <div class="public-details">
        <div>
          <h1>{data.image.title}</h1>
          <p>
            {data.image.width} × {data.image.height} · {data.image.extension.toUpperCase()} · {bytes(
              data.image.size
            )}
          </p>
        </div>
        <button class="button" onclick={copy}>
          <Icon name={copied ? 'check' : 'link'} />{copied ? 'Copied' : 'Copy link'}
        </button>{#if data.image.allow_download}<a
            class="button primary"
            href={data.src + (data.src.includes('?') ? '&' : '?') + 'download=true'}
            download
          >
            <Icon name="download" />Download image
          </a>{/if}
      </div>
      {#if data.image.description}<p class="shared-description">{data.image.description}</p>{/if}
      <ReportImage image={data.image.id} share={data.share} />
      <Comments image={data.image.id} share={data.share} album={data.album} />
      {#if data.image.metadata}<details class="shared-metadata">
          <summary>Image metadata</summary>
          <pre>{JSON.stringify(
              {
                original_filename: data.image.original_filename,
                sha256: data.image.sha256,
                ...data.image.metadata
              },
              null,
              2
            )}</pre>
        </details>{/if}
    </main>
    <BrandFooter />
  </div>
{:else if data.challenge}
  <main class="protected-share">
    <a class="brand" href="/"><Brand /></a>
    <div class="protected-art" style="width:220px;height:auto;margin:10px auto;color:var(--accent)">
      <StatusArt kind={data.challenge.password_required ? 'password' : 'private'} />
    </div>
    <h1>A little privacy.</h1>
    <p>This image is shared with restricted access.</p>
    {#if data.challenge.sign_in_required}<div class="sign-in-note">
        <p>Sign in with an account selected by the owner, then return to this page.</p>
        <a class="button" href="/" target="_blank" rel="noopener">Sign in</a><button
          class="button ghost"
          onclick={() => invalidateAll()}
        >
          Check access
        </button>
      </div>{/if}
    {#if data.challenge.password_required}<form
        onsubmit={(e) => {
          e.preventDefault();
          unlock();
        }}
      >
        <label>
          Share password<input
            type="password"
            autocomplete="current-password"
            bind:value={password}
            required
            maxlength="128"
          />
        </label>{#if unlockError}<p role="alert" class="form-error">{unlockError}</p>{/if}<button
          class="button primary full"
          disabled={busy}
        >
          {busy ? 'Unlocking…' : 'Unlock image'}
        </button>
      </form>{/if}
    <a class="text-button" href="/">Back to workspace</a>
  </main>
{/if}

<style>
  .protected-share {
    width: min(440px, 100%);
    padding: 64px 24px;
    margin: auto;
  }
  .protected-share .brand {
    padding: 0;
    margin-bottom: 40px;
  }
  .protected-art {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 90px;
    height: 90px;
    border: 1px solid var(--line);
    background: radial-gradient(circle at 30% 20%, #b7a1ff25, transparent);
    border-radius: 24px;
    color: var(--accent-ink, var(--accent));
    margin-bottom: 30px;
  }
  .protected-share h1 {
    font-size: 32px;
    letter-spacing: -1px;
  }
  .protected-share > p,
  .sign-in-note p {
    font-size: 13px;
    line-height: 1.7;
    color: var(--muted);
  }
  .protected-share form {
    display: grid;
    gap: 20px;
    margin: 28px 0;
  }
  .protected-share > .text-button {
    display: block;
    margin-top: 24px;
  }
  .shared-description {
    white-space: pre-wrap;
    font-size: 14px;
    line-height: 1.8;
    margin-top: 24px;
  }
  .shared-metadata {
    padding: 18px 0;
    color: var(--muted);
    font-size: 12px;
  }
  .shared-metadata pre {
    overflow: auto;
    max-height: 400px;
    font-size: 11px;
  }
  .sign-in-note {
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: 10px;
    margin: 22px 0;
  }

  .public-view {
    min-height: 100vh;
    background: radial-gradient(ellipse at 40% 35%, #b7a1ff05, transparent 65%);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 25px 40px;
    border-bottom: 1px solid var(--line);
  }
  header > span {
    font-size: 0.8125rem;
    color: var(--faint);
  }
  header .brand {
    padding: 0;
  }
  header .button {
    font-size: 0.75rem;
  }
  main {
    max-width: 1250px;
    margin: auto;
    padding: 35px 40px;
  }
  .public-image {
    display: flex;
    align-items: center;
    justify-content: center;
    background: #111216;
    border: 1px solid var(--line);
    border-radius: 14px;
    overflow: hidden;
  }
  .public-image img {
    max-width: 100%;
    max-height: calc(100vh - 285px);
    object-fit: contain;
  }
  .public-details {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 25px;
  }
  .public-details > div {
    flex: 1;
    min-width: 0;
  }
  .public-details h1 {
    font-size: 1.25rem;
    letter-spacing: -0.4px;
    overflow-wrap: anywhere;
  }
  .public-details p {
    font-size: 0.75rem;
    color: var(--faint);
    margin-top: 8px;
  }
  @media (max-width: 600px) {
    header {
      padding: 18px;
    }
    header > span {
      display: none;
    }
    main {
      padding: 22px 16px;
    }
    .public-details {
      flex-wrap: wrap;
    }
    .public-details > div {
      flex: 1 1 100%;
      margin-bottom: 8px;
    }
    .public-details .button {
      flex: 1;
      font-size: 0.75rem;
    }
    .public-image img {
      max-height: 60vh;
    }
  }
</style>
