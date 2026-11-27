<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import { api, bytes } from './types';
  import { branding, brandAsset, type Branding as BrandConfig } from './branding';
  import { themes } from './themes';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  let { toast }: { toast: (value: string) => void } = $props();
  type Asset = { id: string; kind: 'logo' | 'favicon' | 'font'; mime: string; size: number };
  let form = $state<BrandConfig | null>(null),
    assets = $state<Asset[]>([]),
    locked = $state<string[]>([]),
    source = $state('database'),
    busy = $state(false),
    error = $state(''),
    resetOpen = $state(false),
    removing = $state<Asset | null>(null);
  async function load() {
    try {
      const response = await api<{
        branding: BrandConfig;
        source: string;
        locked_fields: string[];
      }>('/admin/branding');
      form = structuredClone(response.branding);
      source = response.source;
      locked = response.locked_fields;
      assets = await api<Asset[]>('/admin/branding/assets');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(load);
  async function save() {
    if (!form) return;
    busy = true;
    error = '';
    try {
      const value = await api<BrandConfig>('/admin/branding', 'PUT', form);
      branding.set(value);
      toast('Your application branding is live');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function upload(event: Event, kind: Asset['kind']) {
    const input = event.target as HTMLInputElement,
      file = input.files?.[0];
    if (!file || !form) return;
    busy = true;
    error = '';
    try {
      const data = new FormData();
      data.append('file', file);
      const response = await fetch('/api/v1/admin/branding/assets/' + kind, {
        method: 'POST',
        body: data
      });
      const result = await response.json();
      if (!response.ok) throw new Error(result.error || 'The asset could not be uploaded.');
      form[kind] = result.id;
      assets = await api<Asset[]>('/admin/branding/assets');
      toast('Asset uploaded. Save branding to publish your selection.');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      input.value = '';
      busy = false;
    }
  }
  async function reset() {
    busy = true;
    try {
      const value = await api<BrandConfig>('/admin/branding', 'DELETE');
      branding.set(value);
      form = structuredClone($state.snapshot(value));
      resetOpen = false;
      toast('Deployment branding defaults restored');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function remove() {
    if (!removing) return;
    busy = true;
    try {
      await api('/admin/branding/asset/' + removing.id, 'DELETE');
      assets = assets.filter((a) => a.id !== removing!.id);
      removing = null;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel branding-panel">
  <div class="branding-heading">
    <div>
      <div class="eyebrow">MAKE IT YOURS</div>
      <h2>Application branding</h2>
      <p>Bring your identity to the workspace and every public page.</p>
    </div>
    <Icon name="sparkles" size={28} />
  </div>
  {#if error}<p class="form-error" role="alert">{error}</p>{/if}
  {#if form}
    <div
      class="brand-preview"
      style:--preview-accent={form.accent}
      style:background={form.background || 'var(--surface)'}
    >
      <img src={form.logo ? brandAsset(form.logo) : '/favicon.svg'} alt="" />
      <div>
        <strong>{form.name}</strong>
        <p>{form.description}</p>
      </div>
      <span>Preview</span>
    </div>
    {#if source === 'file'}<p class="form-hint">
        Your operator manages branding in configuration files. Uploaded asset IDs can be used there.
      </p>{:else}<p class="form-hint">
        Saved changes are live immediately. {#if locked.length}Environment variables own {locked.join(
            ' and '
          )}; change those fields in deployment settings.{/if}
      </p>{/if}
    <form
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <fieldset disabled={source === 'file' || busy}>
        <div class="brand-fields">
          <label>
            Application name<input
              aria-label="Application name"
              maxlength="40"
              required
              bind:value={form.name}
              disabled={locked.includes('name')}
            />
          </label>
          <label>
            Default theme<select
              use:customSelect={form.default_theme}
              aria-label="Default application theme"
              bind:value={form.default_theme}
            >
              {#each themes as theme}<option value={theme.id}>{theme.name}</option>{/each}
            </select>
          </label>
          <label>
            Accent color<input
              aria-label="Application accent color"
              type="color"
              bind:value={form.accent}
              disabled={locked.includes('accent')}
            />
          </label>
          <div class="background-setting">
            <label>
              <input
                type="checkbox"
                checked={form.background !== null}
                onchange={(e) =>
                  form && (form.background = e.currentTarget.checked ? '#0d0e12' : null)}
              />Custom background
            </label>{#if form.background}<input
                aria-label="Application background color"
                type="color"
                bind:value={form.background}
              />{/if}
          </div>
          <label class="full">
            Application description<textarea
              aria-label="Application description"
              maxlength="500"
              rows="2"
              bind:value={form.description}></textarea>
          </label>
          <label>
            Login heading<textarea
              aria-label="Login branding heading"
              maxlength="160"
              rows="2"
              bind:value={form.login_heading}></textarea>
          </label>
          <label>
            Login introduction<textarea
              aria-label="Login branding introduction"
              maxlength="500"
              rows="2"
              bind:value={form.login_subtitle}></textarea>
          </label>
          <label class="full">
            Footer text<input
              aria-label="Application footer"
              maxlength="500"
              bind:value={form.footer}
            />
          </label>
          <label>
            Support URL<input
              aria-label="Support URL"
              type="url"
              placeholder="https://"
              bind:value={form.support_url}
            />
          </label>
          <label>
            Terms URL<input
              aria-label="Terms URL"
              type="url"
              placeholder="https://"
              bind:value={form.terms_url}
            />
          </label>
          <label>
            Privacy URL<input
              aria-label="Privacy URL"
              type="url"
              placeholder="https://"
              bind:value={form.privacy_url}
            />
          </label>
        </div>
        <h3>Brand assets</h3>
        <p class="form-hint">
          Public assets, stored with your database backup. Raster images are normalized to PNG.
          Fonts use WOFF2. Maximum 2 MiB per file.
        </p>
        <div class="brand-fields">
          {#each ['logo', 'favicon', 'font'] as kind}<div class="asset-control">
              <label>
                {kind === 'font' ? 'Custom font' : kind === 'favicon' ? 'Favicon' : 'Logo'}<select
                  use:customSelect={form[kind as 'logo' | 'favicon' | 'font']}
                  aria-label={`Branding ${kind}`}
                  bind:value={form[kind as 'logo' | 'favicon' | 'font']}
                >
                  <option value={null}>
                    Default
                  </option>{#each assets.filter((a) => a.kind === kind) as asset}<option
                      value={asset.id}
                    >
                      {asset.id.slice(0, 8)} · {bytes(asset.size)}
                    </option>{/each}
                </select>
              </label><label class="button">
                Upload {kind}<input
                  class="sr-only"
                  type="file"
                  accept={kind === 'font'
                    ? '.woff2'
                    : 'image/png,image/jpeg,image/webp,image/x-icon'}
                  aria-label={`Upload branding ${kind}`}
                  onchange={(e) => upload(e, kind as Asset['kind'])}
                />
              </label>
            </div>{/each}
        </div>
        <h3>Social links</h3>
        {#each form.social_links as link, index}<div class="social-editor">
            <input
              aria-label={`Social link ${index + 1} label`}
              placeholder="Label"
              maxlength="40"
              bind:value={link.label}
            /><input
              aria-label={`Social link ${index + 1} URL`}
              type="url"
              placeholder="https://"
              bind:value={link.url}
            /><button
              type="button"
              class="icon-button"
              aria-label={`Remove social link ${index + 1}`}
              onclick={() => form?.social_links.splice(index, 1)}
            >
              <Icon name="close" />
            </button>
          </div>{/each}
        <button
          type="button"
          class="button small"
          disabled={form.social_links.length >= 8}
          onclick={() => form?.social_links.push({ label: '', url: '' })}
        >
          <Icon name="plus" />Add social link
        </button>
        <div class="modal-actions">
          <button type="button" class="button" onclick={() => (resetOpen = true)}>
            Restore deployment defaults
          </button><button class="button primary" type="submit">
            <Icon name="check" />Save branding
          </button>
        </div>
      </fieldset>
    </form>
    {#if assets.length}<details class="asset-inventory">
        <summary>Manage {assets.length} public assets</summary>{#each assets as asset}<div>
            <span>{asset.kind} · {asset.id.slice(0, 8)} · {bytes(asset.size)}</span><button
              class="text-button"
              disabled={busy || [form.logo, form.favicon, form.font].includes(asset.id)}
              onclick={() => (removing = asset)}
            >
              Remove
            </button>
          </div>{/each}
      </details>{/if}
  {:else if !error}<p role="status" class="muted">Loading branding…</p>{/if}
</section>
{#if resetOpen}<Modal title="Restore deployment branding?" close={() => (resetOpen = false)}>
    <p>
      This removes the saved branding override and restores your deployment's configured defaults.
      Uploaded assets remain available.
    </p>
    <div class="modal-actions">
      <button class="button" onclick={() => (resetOpen = false)}>Cancel</button><button
        class="button primary"
        disabled={busy}
        onclick={reset}
      >
        Restore defaults
      </button>
    </div>
  </Modal>{/if}
{#if removing}<Modal title="Remove this branding asset?" close={() => (removing = null)}>
    <p>
      The server refuses to remove an asset selected in saved branding. Already cached copies may
      remain in browsers for up to one day.
    </p>
    <div class="modal-actions">
      <button class="button" onclick={() => (removing = null)}>Cancel</button><button
        class="button danger"
        disabled={busy}
        onclick={remove}
      >
        Remove asset
      </button>
    </div>
  </Modal>{/if}

<style>
  .branding-panel {
    padding: 28px;
    margin-top: 24px;
  }
  .branding-heading {
    display: flex;
    justify-content: space-between;
    gap: 20px;
  }
  .branding-heading p,
  .brand-preview p {
    font-size: 12px;
    line-height: 1.7;
    color: var(--muted);
  }
  .branding-heading > :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .brand-preview {
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 24px;
    border: 1px solid var(--preview-accent);
    border-radius: 12px;
    margin: 24px 0;
  }
  .brand-preview img {
    width: 48px;
    height: 48px;
    object-fit: contain;
  }
  .brand-preview strong {
    font-size: 22px;
  }
  .brand-preview > span {
    margin-left: auto;
    font-size: 10px;
    color: var(--muted);
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
    min-width: 0;
  }
  .brand-fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 20px;
    margin: 20px 0;
  }
  .brand-fields .full {
    grid-column: 1/-1;
  }
  h3 {
    font-size: 15px;
    margin-top: 28px;
  }
  .brand-fields input[type='color'] {
    height: 40px;
    width: 80px;
    padding: 4px;
  }
  .background-setting {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .background-setting label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .background-setting input[type='checkbox'] {
    width: 16px;
  }
  .asset-control {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .asset-control .button {
    align-self: flex-start;
  }
  .social-editor {
    display: flex;
    gap: 12px;
    margin: 12px 0;
  }
  .social-editor input:first-child {
    width: 30%;
  }
  .asset-inventory {
    margin-top: 24px;
    font-size: 12px;
  }
  .asset-inventory > div {
    display: flex;
    justify-content: space-between;
    padding: 12px 0;
    border-bottom: 1px solid var(--line);
  }
  .asset-inventory summary {
    cursor: pointer;
    color: var(--muted);
  }
  @media (max-width: 600px) {
    .branding-panel {
      padding: 20px;
    }
    .brand-fields {
      grid-template-columns: 1fr;
    }
    .brand-preview {
      padding: 16px;
    }
    .brand-preview > span {
      display: none;
    }
    .social-editor {
      flex-wrap: wrap;
    }
    .social-editor input:first-child {
      width: 100%;
    }
    .social-editor input:nth-child(2) {
      flex: 1;
      min-width: 0;
    }
  }
</style>
