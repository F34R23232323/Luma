<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  type InstallPrompt = Event & {
    prompt: () => Promise<void>;
    userChoice: Promise<{ outcome: string }>;
  };
  let supported = $state(false),
    enabled = $state(false),
    busy = $state(false),
    error = $state(''),
    prompt = $state<InstallPrompt | null>(null),
    installed = $state(false);
  onMount(() => {
    supported = 'serviceWorker' in navigator && isSecureContext;
    enabled = localStorage.getItem('luma-offline') === 'enabled';
    installed = matchMedia('(display-mode: standalone)').matches;
    const listener = (e: Event) => {
      e.preventDefault();
      prompt = e as InstallPrompt;
    };
    const done = () => {
      installed = true;
      prompt = null;
    };
    window.addEventListener('beforeinstallprompt', listener);
    window.addEventListener('appinstalled', done);
    return () => {
      window.removeEventListener('beforeinstallprompt', listener);
      window.removeEventListener('appinstalled', done);
    };
  });
  async function toggle() {
    busy = true;
    error = '';
    try {
      if (enabled) {
        const regs = await navigator.serviceWorker.getRegistrations();
        await Promise.all(
          regs
            .filter((r) =>
              (r.active || r.waiting || r.installing)?.scriptURL.endsWith('/luma-sw.js')
            )
            .map((r) => r.unregister())
        );
        await Promise.all(
          (await caches.keys())
            .filter((k) => k.startsWith('luma-offline-'))
            .map((k) => caches.delete(k))
        );
        localStorage.removeItem('luma-offline');
        enabled = false;
      } else {
        await navigator.serviceWorker.register('/luma-sw.js', { scope: '/' });
        await navigator.serviceWorker.ready;
        localStorage.setItem('luma-offline', 'enabled');
        enabled = true;
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function install() {
    if (!prompt) return;
    await prompt.prompt();
    await prompt.userChoice;
    prompt = null;
  }
</script>

<section class="pwa-settings">
  <div class="setting-row">
    <div>
      <h4><Icon name="monitor" size={17} />A space on your home screen</h4>
      <p>
        {installed
          ? 'Luma is running as an installed app.'
          : 'Use your browser’s Install app or Add to Home Screen menu for a dedicated window.'}
      </p>
    </div>
    {#if prompt && !installed}<button class="button small" onclick={install}>
        Install Luma
      </button>{/if}
  </div>
  <div class="setting-row">
    <div>
      <h4>Offline connection page</h4>
      <p>
        Enable on this device to see a helpful page when disconnected. Only that generic page is
        cached; your images and account data always require a live connection.
      </p>
    </div>
    <button
      class="toggle"
      role="switch"
      aria-label="Offline connection page"
      aria-checked={enabled}
      class:active={enabled}
      disabled={busy || !supported}
      onclick={toggle}
    >
      <span></span>
    </button>
  </div>
  {#if !supported}<p class="form-hint">
      Service workers require HTTPS (or localhost) and a supported browser.
    </p>{/if}{#if error}<p class="inline-error" role="alert">{error}</p>{/if}
</section>

<style>
  .pwa-settings {
    border-top: 1px solid var(--line);
    margin-top: 28px;
    padding-top: 12px;
  }
  .pwa-settings h4 {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .pwa-settings h4 :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
</style>
