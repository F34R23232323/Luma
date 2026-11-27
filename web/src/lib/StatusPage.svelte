<script lang="ts">
  import Brand from './Brand.svelte';
  import BrandFooter from './BrandFooter.svelte';
  import Icon from './Icon.svelte';
  import StatusArt from './StatusArt.svelte';
  import { branding } from './branding';
  import { statuses } from './status';
  let {
    kind = '404',
    message = '',
    retry
  }: { kind?: string; message?: string; retry?: () => void } = $props();
  const state = $derived(statuses[kind] || statuses['500']);
</script>

<svelte:head>
  <title>{state.label} · {$branding.name}</title><meta name="robots" content="noindex" />
</svelte:head>
<main class="status-page" style={`--status-color:${state.color}`}>
  <a class="brand" href="/"><Brand /></a>
  <div class="status-content">
    <div class="status-art"><StatusArt {kind} /></div>
    <div class="eyebrow">{state.label}</div>
    <h1>{state.title}</h1>
    <p>{message && message !== 'Internal Error' ? message : state.description}</p>
    <div class="status-actions">
      {#if retry}<button class="button primary" onclick={retry}>
          <Icon name="refresh" size={17} />Try again
        </button>{:else if ['429', '500', '502', '503', 'offline'].includes(kind)}<button
          class="button primary"
          onclick={() => location.reload()}
        >
          <Icon name="refresh" size={17} />Try again
        </button>{/if}<a
        class="button"
        class:primary={!retry && !['429', '500', '502', '503', 'offline'].includes(kind)}
        href="/"
      >
        <Icon name={['401', 'private'].includes(kind) ? 'lock' : 'grid'} size={17} />{[
          '401',
          'private'
        ].includes(kind)
          ? 'Sign in'
          : 'Back to your workspace'}
      </a>
    </div>
    {#if $branding.support_url}<a
        class="status-support"
        href={$branding.support_url}
        target="_blank"
        rel="noopener noreferrer"
      >
        Get help <Icon name="external" size={13} />
      </a>{/if}
  </div>
  <BrandFooter />
</main>

<style>
  .status-page {
    min-height: 100dvh;
    padding: 40px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-direction: column;
    background: radial-gradient(
      ellipse at center,
      color-mix(in srgb, var(--status-color) 4%, transparent),
      transparent 65%
    );
    text-align: center;
  }
  .status-page > .brand {
    align-self: flex-start;
  }
  .status-content {
    margin: 48px 0;
    max-width: 560px;
  }
  .status-art {
    width: 260px;
    max-width: 100%;
    margin: 0 auto 25px;
    color: var(--status-color);
  }
  .eyebrow {
    color: var(--status-color);
    font-size: 10px;
    letter-spacing: 2.5px;
  }
  .status-content h1 {
    font-size: clamp(28px, 4vw, 38px);
    letter-spacing: -1.3px;
    font-weight: 550;
    line-height: 1.2;
    margin: 20px 0;
  }
  .status-content p {
    max-width: 450px;
    margin: 0 auto 28px;
    color: var(--muted);
    font-size: 14px;
    line-height: 1.8;
  }
  .status-actions {
    display: flex;
    justify-content: center;
    flex-wrap: wrap;
    gap: 12px;
  }
  .status-support {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    margin-top: 24px;
    font-size: 12px;
    color: var(--muted);
  }
  @media (max-width: 600px) {
    .status-page {
      padding: 24px;
    }
    .status-content {
      margin: 35px 0;
    }
    .status-art {
      width: 230px;
    }
    .status-content p {
      font-size: 13px;
    }
  }
</style>
