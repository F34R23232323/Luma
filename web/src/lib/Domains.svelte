<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import { api, type User } from './types';
  let { user, toast }: { user: User; toast: (message: string) => void } = $props();
  type Domain = {
    id: string;
    hostname: string;
    kind: string;
    path_prefix: string;
    challenge: string;
    verified_at: string | null;
    checked_at: string | null;
    healthy: boolean;
    health_error: string | null;
  };
  let domains = $state<Domain[]>([]);
  let application = $state('');
  let open = $state(false);
  let hostname = $state('');
  let kind = $state('image');
  let prefix = $state('/i/');
  let busy = $state('');
  let error = $state('');
  let remove = $state<Domain | null>(null);
  const allowed = $derived(
    user.permissions.includes('*') || user.permissions.includes('admin:domains')
  );
  async function load() {
    if (!allowed) return;
    try {
      const result = await api<{ domains: Domain[]; application_url: string }>('/admin/domains');
      domains = result.domains;
      application = result.application_url;
    } catch (e) {
      toast((e as Error).message);
    }
  }
  onMount(load);
  async function add() {
    busy = 'new';
    error = '';
    try {
      await api('/admin/domains', 'POST', {
        hostname,
        kind,
        path_prefix: kind === 'short' ? '/r/' : prefix
      });
      open = false;
      hostname = '';
      await load();
      toast('Domain added. Publish its DNS record to verify ownership.');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = '';
    }
  }
  async function check(d: Domain, action: 'verify' | 'health') {
    busy = d.id;
    try {
      const result = await api<{ healthy?: boolean; error?: string }>(
        `/admin/domains/${d.id}/${action}`,
        'POST'
      );
      toast(
        action === 'verify'
          ? 'Domain ownership verified'
          : result.healthy
            ? 'HTTPS and routing checks passed'
            : result.error || 'Domain health check failed'
      );
    } catch (e) {
      toast((e as Error).message);
    } finally {
      await load();
      busy = '';
    }
  }
</script>

{#if allowed}
  <section class="panel domains-panel">
    <div class="section-heading">
      <div>
        <h3>Delivery domains</h3>
        <p>Use your own address for images and short links.</p>
      </div>
      <button
        class="button small"
        onclick={() => {
          open = true;
          error = '';
        }}
      >
        <Icon name="plus" size={15} />Add domain
      </button>
    </div>
    <div class="primary-domain">
      <Icon name="globe" />
      <div><strong>Primary application</strong><span>{application}</span></div>
      <span class="status-pill">Sign-in & uploads</span>
    </div>
    {#each domains as d}
      <article class="domain-card">
        <div class="domain-heading">
          <div>
            <strong>{d.hostname}</strong><small>
              {d.kind === 'short' ? 'Short links' : 'Image delivery'} · {d.path_prefix}{d.kind ===
              'short'
                ? '{id}'
                : '{id}.{format}'}
            </small>
          </div>
          <span class="status-pill" class:revoked={!d.verified_at}>
            {!d.verified_at
              ? 'DNS verification needed'
              : d.healthy
                ? 'HTTPS healthy'
                : 'Verified · check HTTPS'}
          </span>
        </div>
        <details open={!d.verified_at}>
          <summary>DNS & reverse proxy instructions</summary>
          <ol>
            <li>
              Point an A/AAAA record for <code>{d.hostname}</code> to your reverse proxy. Remove stale
              IPv6 records if your server has no IPv6.
            </li>
            <li>Add a TXT record named <code>_luma.{d.hostname}</code> with this value:</li>
          </ol>
          <div class="challenge">
            <code>{d.challenge}</code><button
              class="icon-button"
              aria-label={`Copy verification value for ${d.hostname}`}
              onclick={async () => {
                try {
                  await navigator.clipboard.writeText(d.challenge);
                  toast('DNS value copied');
                } catch {
                  toast('Clipboard unavailable. Select and copy the value.');
                }
              }}
            >
              <Icon name="copy" size={16} />
            </button>
          </div>
          <ol start="3">
            <li>Keep the TXT record, then verify ownership below.</li>
            <li>
              Serve HTTPS with a valid certificate and proxy this hostname to the Luma frontend or
              API. Preserve the original Host header. Image paths are <code>{d.path_prefix}</code>;
              short domains also accept <code>/s/</code> aliases.
            </li>
          </ol>
          <p class="muted">
            Delivery domains accept public/unlisted media and unrestricted capability links.
            Sign-in, password unlocks and account-restricted links use the primary application.
            Session cookies are host-only; delivery requests ignore credentials.
          </p>
        </details>
        {#if d.health_error}<p class="inline-error">{d.health_error}</p>{/if}
        <div class="domain-actions">
          <button class="button small" disabled={!!busy} onclick={() => check(d, 'verify')}>
            {busy === d.id ? 'Checking…' : d.verified_at ? 'Recheck DNS' : 'Verify DNS'}
          </button><button
            class="button small"
            disabled={!!busy || !d.verified_at}
            onclick={() => check(d, 'health')}
          >
            Check HTTPS
          </button>{#if d.checked_at}<small>
              Checked {new Date(d.checked_at).toLocaleString()}
            </small>{/if}<button
            class="icon-button"
            aria-label={`Remove domain ${d.hostname}`}
            disabled={!!busy}
            onclick={() => (remove = d)}
          >
            <Icon name="trash" size={16} />
          </button>
        </div>
      </article>
    {:else}<p class="panel-empty">
        Your primary address works now. Add a domain when its DNS and reverse proxy are ready.
      </p>{/each}
  </section>
{/if}
{#if open}<Modal
    title="Add a delivery domain"
    subtitle="Verify ownership before this instance accepts the hostname."
    close={() => (open = false)}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        add();
      }}
    >
      <label>
        Hostname<input
          required
          autocomplete="off"
          placeholder="images.example.com"
          bind:value={hostname}
        />
      </label><label>
        Purpose<select use:customSelect={kind} bind:value={kind}>
          <option value="image">Image delivery</option><option value="short">Short links</option>
        </select>
      </label>{#if kind === 'image'}<label>
          Image URL pattern<select use:customSelect={prefix} bind:value={prefix}>
            <option value="/i/">/i/{'{id}.{format}'}</option><option value="/img/">
              /img/{'{id}.{format}'}
            </option><option value="/media/">/media/{'{id}.{format}'}</option>
          </select>
        </label>{:else}<p>
          Short URLs use <code>/r/{'{id}'}</code>. Managed share aliases use
          <code>/s/{'{alias}'}</code>.
        </p>{/if}{#if error}<p class="inline-error" role="alert">{error}</p>{/if}<button
        class="button primary"
        disabled={!!busy}
      >
        {busy === 'new' ? 'Adding…' : 'Add domain'}
      </button>
    </form>
  </Modal>{/if}
{#if remove}<Modal
    title="Remove this domain?"
    subtitle="Existing links on this hostname will stop working. Images and primary application URLs are preserved. Profiles using it fall back to the primary URL."
    close={() => (remove = null)}
  >
    <button
      class="button danger"
      onclick={async () => {
        if (!remove) return;
        try {
          await api(`/admin/domains/${remove.id}`, 'DELETE');
          remove = null;
          await load();
          toast('Delivery domain removed');
        } catch (e) {
          toast((e as Error).message);
        }
      }}
    >
      Remove domain
    </button>
  </Modal>{/if}

<style>
  .domains-panel {
    margin-top: 24px;
  }
  .section-heading p {
    color: var(--muted);
    font-size: 13px;
    margin: 6px 0 0;
  }
  .primary-domain,
  .domain-heading,
  .domain-actions,
  .challenge {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .primary-domain {
    padding: 18px;
    background: var(--surface-hover);
    border-radius: 12px;
    margin-bottom: 16px;
  }
  .primary-domain > div {
    flex: 1;
    min-width: 0;
  }
  .primary-domain span,
  .primary-domain strong {
    display: block;
  }
  .primary-domain > div span {
    font-size: 13px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .domain-card {
    border-top: 1px solid var(--border);
    padding: 22px 0 0;
    margin-top: 20px;
  }
  .domain-heading {
    justify-content: space-between;
    flex-wrap: wrap;
  }
  .domain-heading strong {
    font-size: 15px;
    overflow-wrap: anywhere;
  }
  .domain-heading small {
    display: block;
    color: var(--muted);
    margin-top: 6px;
  }
  .domain-card details {
    margin: 16px 0;
  }
  .domain-card summary {
    cursor: pointer;
    font-size: 13px;
    color: var(--accent-ink, var(--accent));
  }
  .domain-card li,
  .muted {
    font-size: 13px;
    line-height: 1.7;
    color: var(--muted);
  }
  .domain-card ol {
    padding-left: 24px;
  }
  .challenge {
    padding: 12px;
    background: var(--surface-hover);
    border: 1px solid var(--border);
    border-radius: 10px;
    justify-content: space-between;
  }
  .challenge code {
    word-break: break-all;
    font-size: 12px;
  }
  .domain-actions {
    flex-wrap: wrap;
  }
  .domain-actions small {
    font-size: 11px;
    color: var(--muted);
    flex: 1;
  }
  .domain-actions > .icon-button {
    margin-left: auto;
  }
  form {
    display: grid;
    gap: 18px;
  }
  code {
    font-size: 12px;
  }
  .primary-domain > .status-pill {
    white-space: nowrap;
  }
  @media (max-width: 600px) {
    .primary-domain > .status-pill {
      flex-basis: 100%;
      text-align: center;
    }
    .primary-domain {
      flex-wrap: wrap;
    }
    .section-heading {
      gap: 16px;
    }
    .domain-actions small {
      flex-basis: 100%;
    }
  }
</style>
