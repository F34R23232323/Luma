<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import { api, copy, type Media } from './types';
  type Created = {
    id: string;
    url: string;
    viewer_url: string;
    short_url: string;
    alias: string;
    allow_transform?: boolean;
  };
  let {
    image,
    close,
    created,
    toast
  }: {
    image: Media;
    close: () => void;
    created: (share: Created) => void;
    toast: (s: string) => void;
  } = $props();
  let label = $state('');
  let alias = $state('');
  let password = $state('');
  let emails = $state('');
  let expiry = $state('168');
  let maxViews = $state<number | undefined>();
  let maxDownloads = $state<number | undefined>();
  let metadata = $state(false);
  let description = $state(false);
  let original = $state(true);
  let transformations = $state(true);
  let busy = $state(false);
  let error = $state('');
  let result = $state<Created | null>(null);
  async function save() {
    busy = true;
    error = '';
    try {
      result = await api<Created>('/shares', 'POST', {
        image_id: image.id,
        label,
        alias,
        password,
        users: emails
          .split(/[,\n]/)
          .map((v) => v.trim())
          .filter(Boolean),
        expires_hours: expiry ? Number(expiry) : null,
        max_views: maxViews || null,
        max_downloads: maxDownloads || null,
        show_metadata: metadata,
        show_description: description,
        allow_original: original,
        allow_transform: transformations
      });
      created({ ...result, allow_transform: transformations });
      toast('Share link created');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function copyLink(value: string) {
    try {
      await copy(value);
      toast('Share link copied');
    } catch (e) {
      toast((e as Error).message);
    }
  }
</script>

<Modal
  title={result ? 'Ready to share' : 'Share with care'}
  subtitle={result
    ? 'Keep these links somewhere safe. You can revoke access at any time.'
    : 'Choose who can open this image and what the link allows.'}
  close={() => {
    if (!busy) close();
  }}
>
  {#if result}<div class="created-links">
      {#each [['Direct image', result.url], ['Image viewer', result.viewer_url], ['Short link', result.short_url]] as [name, url]}<label>
          {name}
          <div>
            <input aria-label={name} readonly value={url} /><button
              class="button"
              aria-label={`Copy ${name.toLowerCase()}`}
              onclick={() => copyLink(url)}
            >
              <Icon name="copy" />
            </button>
          </div>
        </label>{/each}
      <div class="share-qr">
        <img
          src={`/api/v1/shares/${result.id}/qr`}
          alt="Share link QR code"
          width="180"
          height="180"
        /><a
          class="text-button"
          href={`/api/v1/shares/${result.id}/qr`}
          download="luma-share-qr.svg"
        >
          Download QR code
        </a>
      </div>
      <p class="form-hint">
        Password and account restrictions require opening the viewer in a browser. Restricted links
        cannot be embedded anonymously in chat apps.
      </p>
      <button class="button primary full" onclick={close}>Done</button>
    </div>{:else}<form
      class="share-options"
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <div class="share-two">
        <label>
          Link label<input maxlength="120" bind:value={label} placeholder="Client review" />
        </label><label>
          Custom alias<input
            maxlength="64"
            minlength="3"
            bind:value={alias}
            placeholder="Generated automatically"
          />
        </label>
      </div>
      <label>
        Expires after<select use:customSelect={expiry} bind:value={expiry}>
          <option value="24">24 hours</option><option value="168">7 days</option><option
            value="720"
          >
            30 days
          </option><option value="8760">1 year</option><option value="">Never</option>
        </select>
      </label>
      <label>
        Link password<input
          type="password"
          autocomplete="new-password"
          minlength="12"
          maxlength="128"
          bind:value={password}
          placeholder="Optional · at least 12 characters"
        />
      </label>
      <label>
        Selected accounts<textarea
          rows="2"
          bind:value={emails}
          placeholder="Optional · email addresses, separated by commas"></textarea>
      </label>
      <p class="form-hint">
        Leave accounts empty to allow anyone with the link and any required password. Selected
        accounts must sign in.
      </p>
      <div class="share-two">
        <label>
          Image request limit<input
            type="number"
            min="1"
            max="1000000000"
            bind:value={maxViews}
            placeholder="Unlimited"
          />
        </label><label>
          Download limit<input
            type="number"
            min="1"
            max="1000000000"
            bind:value={maxDownloads}
            placeholder="Unlimited"
          />
        </label>
      </div>
      <p class="form-hint">
        The request limit counts successful image responses, including downloads. It does not
        estimate unique people. Owner previews and thumbnails do not consume it.
      </p>
      <div class="share-permissions">
        <label><input type="checkbox" bind:checked={original} />Allow original downloads</label>
        <label><input type="checkbox" bind:checked={transformations} />Allow transformations</label>
        <label><input type="checkbox" bind:checked={description} />Show description</label>
        <label>
          <input type="checkbox" bind:checked={metadata} />Include retained image and camera
          metadata
        </label>
      </div>
      {#if metadata}<p class="form-hint">
          Retained metadata can include camera details and location. Include it only if you want
          recipients to see it.
        </p>{/if}
      {#if !original}<p class="form-hint">
          Recipients receive a generated preview up to 1280 pixels. Images displayed in a browser
          can still be saved or captured.
        </p>{/if}
      {#if image.visibility !== 'private'}<p class="form-hint">
          This image is {image.visibility}. Its ordinary direct URL remains accessible without this
          link’s restrictions. Change visibility to Private to require a protected link.
        </p>{/if}
      {#if error}<p class="form-error" role="alert">{error}</p>{/if}
      <button class="button primary full" disabled={busy}>
        <Icon name={busy ? 'loader' : 'link'} class={busy ? 'spin' : ''} />{busy
          ? 'Creating…'
          : 'Create share link'}
      </button>
    </form>{/if}
</Modal>

<style>
  .share-qr {
    display: flex;
    align-items: center;
    gap: 24px;
    flex-wrap: wrap;
  }
  .share-qr img {
    border-radius: 10px;
    border: 8px solid white;
    background: white;
  }
  .share-options {
    display: grid;
    gap: 16px;
  }
  .share-two {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 14px;
  }
  .share-options .form-hint {
    margin: -6px 0 0;
  }
  .share-permissions {
    display: grid;
    gap: 14px;
  }
  .share-permissions label {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
  }
  .share-permissions input {
    width: 16px;
    flex-shrink: 0;
  }
  .created-links {
    display: grid;
    gap: 20px;
  }
  .created-links label > div {
    display: flex;
    gap: 8px;
  }
  .created-links input {
    min-width: 0;
    font-size: 12px;
  }
  .created-links .button {
    flex-shrink: 0;
  }
  @media (max-width: 500px) {
    .share-two {
      grid-template-columns: 1fr;
    }
  }
</style>
