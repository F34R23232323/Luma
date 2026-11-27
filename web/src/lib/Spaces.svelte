<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import { api, bytes, direct, type Folder, type Collection, type Media } from './types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import AlbumDialog from './AlbumDialog.svelte';
  let {
    kind,
    canShare,
    folders,
    collections,
    refresh,
    go,
    toast
  }: {
    kind: string;
    canShare: boolean;
    folders: Folder[];
    collections: Collection[];
    refresh: () => Promise<void>;
    go: (page: 'library', folder?: string, collection?: string) => void;
    toast: (message: string) => void;
  } = $props();
  let search = $state('');
  let album = $state<{ id: string; name: string; cover: string } | null>(null);
  let editing = $state(false);
  let id = $state('');
  let name = $state('');
  let description = $state('');
  let parent = $state('');
  let color = $state('#b7a1ff');
  let icon = $state('folder');
  let cover = $state('');
  let covers = $state<Media[]>([]);
  let coverSearch = $state('');
  let pinned = $state(false);
  let favorite = $state(false);
  let retention = $state<number | undefined>();
  let useDefaults = $state(false);
  let visibility = $state('private');
  let tags = $state('');
  let format = $state('original');
  let quality = $state(90);
  let duplicates = $state('keep');
  let filename = $state('{name}');
  let defaultExpiry = $state<number | undefined>();
  let defaultCollection = $state('');
  let defaultRetain = $state(false);
  let smart = $state(false);
  let ruleText = $state('');
  let ruleTag = $state('');
  let ruleFormat = $state('');
  let ruleSource = $state('');
  let ruleRating = $state(0);
  let ruleSize = $state<number | undefined>();
  let ruleAfter = $state('');
  let ruleDays = $state<number | undefined>();
  let busy = $state(false);
  let error = $state('');
  let removing = $state(false);
  let email = $state('');
  let people = $state<{ id: string; name: string; email: string }[]>([]);
  let shared = $state<{ id: string; name: string; owner: string; count: number; icon: string }[]>(
    []
  );
  let sharedFolder = $state('');
  let sharedPage = $state(0);
  let sharedImages = $state<Media[]>([]);
  let archiveBusy = $state('');
  const isFolder = $derived(kind === 'folders');
  const visibleFolders = $derived(
    folders.filter((f) =>
      `${f.name} ${f.description || ''}`.toLowerCase().includes(search.toLowerCase())
    )
  );
  const visibleCollections = $derived(
    collections.filter((c) =>
      `${c.name} ${c.description}`.toLowerCase().includes(search.toLowerCase())
    )
  );
  function path(folder: Folder) {
    const names = [folder.name];
    let next = folder.parent_id;
    const visited = new Set([folder.id]);
    while (next && !visited.has(next)) {
      visited.add(next);
      const p = folders.find((f) => f.id === next);
      if (!p) break;
      names.unshift(p.name);
      next = p.parent_id;
    }
    return names.join(' / ');
  }
  async function loadCovers() {
    try {
      covers = (
        await api<{ images: Media[] }>(`/images?limit=20&q=${encodeURIComponent(coverSearch)}`)
      ).images;
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function open(item?: Folder | Collection) {
    id = item?.id || '';
    name = item?.name || '';
    description = item?.description || '';
    pinned = item?.pinned || false;
    cover = item?.cover_image || '';
    coverSearch = '';
    error = '';
    removing = false;
    const f = item as Folder | undefined;
    parent = f?.parent_id || '';
    color = f?.color || '#b7a1ff';
    icon = f?.icon || 'folder';
    favorite = f?.favorite || false;
    retention = f?.retention_days || undefined;
    const defaults = f?.defaults || {};
    useDefaults = Object.keys(defaults).length > 0;
    visibility = String(defaults.visibility || 'private');
    tags = Array.isArray(defaults.tags) ? defaults.tags.join(', ') : '';
    format = String(defaults.format || 'original');
    quality = Number(defaults.quality || 90);
    duplicates = String(defaults.duplicates || 'keep');
    filename = String(defaults.filename_pattern || '{name}');
    defaultExpiry = defaults.expires_hours ? Number(defaults.expires_hours) : undefined;
    defaultCollection = String(defaults.collection || '');
    defaultRetain = !!defaults.retain_metadata;
    const rules = (item as Collection | undefined)?.rules;
    smart = !!rules;
    ruleText = String(rules?.q || '');
    ruleTag = String(rules?.tag || '');
    ruleFormat = String(rules?.format || '');
    ruleSource = String(rules?.source || '');
    ruleRating = Number(rules?.rating || 0);
    ruleSize = rules?.min_size ? Number(rules.min_size) / 1048576 : undefined;
    ruleAfter = String(rules?.after || '');
    ruleDays = rules?.recent_days ? Number(rules.recent_days) : undefined;
    people = [];
    email = '';
    editing = true;
    await loadCovers();
    if (isFolder && id)
      try {
        people = await api(`/folders/${id}/permissions`);
      } catch (e) {
        error = (e as Error).message;
      }
  }
  async function save() {
    busy = true;
    error = '';
    try {
      const details = isFolder
        ? {
            name,
            description,
            parent_id: parent || null,
            color,
            icon,
            cover_image: cover || null,
            clear_cover: !cover,
            pinned,
            favorite,
            retention_days: retention || null,
            clear_retention: !retention,
            defaults: useDefaults
              ? {
                  visibility,
                  tags: tags
                    .split(',')
                    .map((s) => s.trim())
                    .filter(Boolean),
                  format,
                  quality,
                  duplicates,
                  filename_pattern: filename,
                  expires_hours: defaultExpiry || null,
                  collection: defaultCollection || null,
                  retain_metadata: defaultRetain
                }
              : {}
          }
        : {
            name,
            description,
            cover_image: cover || null,
            pinned,
            rules: smart
              ? {
                  q: ruleText,
                  tag: ruleTag,
                  format: ruleFormat,
                  source: ruleSource,
                  rating: ruleRating || null,
                  min_size: ruleSize === undefined ? null : Math.round(ruleSize * 1048576),
                  after: ruleAfter,
                  recent_days: ruleDays || null
                }
              : null
          };
      await api(`/${kind}${id ? '/' + id : ''}`, id ? 'PATCH' : 'POST', details);
      await refresh();
      editing = false;
      toast(`${isFolder ? 'Folder' : 'Collection'} saved`);
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function remove() {
    busy = true;
    error = '';
    try {
      await api(`/${kind}/${id}`, 'DELETE');
      await refresh();
      editing = false;
      removing = false;
      toast(`${isFolder ? 'Folder' : 'Collection'} removed`);
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function access(address: string, remove = false) {
    busy = true;
    error = '';
    try {
      await api(`/folders/${id}/permissions`, 'POST', { email: address, remove });
      people = await api(`/folders/${id}/permissions`);
      email = '';
      toast(remove ? 'Access revoked' : 'Folder access granted');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function archive(itemId: string) {
    archiveBusy = itemId;
    try {
      const response = await fetch(`/api/v1/${kind}/${itemId}/archive`);
      if (!response.ok) throw new Error((await response.json()).error);
      const url = URL.createObjectURL(await response.blob());
      const a = document.createElement('a');
      a.href = url;
      a.download = `luma-${isFolder ? 'folder' : 'collection'}.zip`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 30000);
      toast('Archive downloaded');
    } catch (e) {
      toast((e as Error).message);
    } finally {
      archiveBusy = '';
    }
  }
  async function drop(e: DragEvent, target: string | null) {
    e.preventDefault();
    const moving = e.dataTransfer?.getData('application/x-luma-folder');
    try {
      if (moving) {
        const f = folders.find((f) => f.id === moving);
        if (f) await api(`/folders/${moving}`, 'PATCH', { name: f.name, parent_id: target });
      } else {
        const image = e.dataTransfer?.getData('text/plain');
        if (image)
          await api(
            `/images/${image}`,
            'PATCH',
            target ? { folder_id: target } : { clear_folder: true }
          );
      }
      await refresh();
      toast('Moved successfully');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function openShared(folder: string, page = 0) {
    try {
      sharedImages = (
        await api<{ images: Media[] }>(`/folders/${folder}/shared-images?page=${page}`)
      ).images;
      sharedFolder = folder;
      sharedPage = page;
    } catch (e) {
      toast((e as Error).message);
    }
  }
  onMount(async () => {
    try {
      shared = await api('/folders/shared');
    } catch (e) {
      toast((e as Error).message);
    }
  });
</script>

<div class="page-heading">
  <div class="eyebrow">{isFolder ? 'A PLACE FOR EVERYTHING' : 'A DIFFERENT POINT OF VIEW'}</div>
  <div class="heading-row">
    <div>
      <h1>{isFolder ? 'A little organization' : 'Better together'}<span>.</span></h1>
      <p>
        {isFolder
          ? 'Give every project a home, and make it your own.'
          : 'Collect by hand, or let your library find the connections.'}
      </p>
    </div>
    <button class="button primary" onclick={() => open()}>
      <Icon name={isFolder ? 'folderplus' : 'plus'} />New {isFolder ? 'folder' : 'collection'}
    </button>
  </div>
</div>
<div class="spaces-toolbar">
  <div class="spaces-search">
    <Icon name="search" size={17} /><input
      aria-label={`Search ${kind}`}
      placeholder={`Search ${kind}…`}
      bind:value={search}
    />
  </div>
  {#if isFolder}<button
      class="button"
      ondragover={(e) => e.preventDefault()}
      ondrop={(e) => drop(e, null)}
    >
      <Icon name="folder" />Drop here to move to root
    </button>{/if}
</div>
<div class="spaces-grid">
  {#if isFolder}{#each visibleFolders as f}<article
        class="space-card"
        draggable="true"
        ondragstart={(e) => e.dataTransfer?.setData('application/x-luma-folder', f.id)}
        ondragover={(e) => e.preventDefault()}
        ondrop={(e) => drop(e, f.id)}
        role="group"
        aria-label={`Folder ${f.name}`}
      >
        <button class="space-open" onclick={() => go('library', f.id)}>
          {#if f.cover_image}<img
              class="space-cover"
              src={`/t/${f.cover_image}.webp`}
              alt=""
            />{:else}<div class="space-symbol" style:color={f.color}>
              <Icon name={f.icon || 'folder'} size={42} />
            </div>{/if}
          <div class="space-title">
            <h3>{f.name}</h3>
            {#if f.pinned}<Icon name="pin" size={14} />{/if}{#if f.favorite}<Icon
                name="star"
                size={14}
              />{/if}
          </div>
          <p>{f.description || path(f)}</p>
          <small>{f.count} {f.count === 1 ? 'image' : 'images'} · {bytes(f.size)}</small>
        </button>
        <div class="space-actions">
          {#if canShare}<button
              class="text-button"
              aria-label={`Share ${f.name} as album`}
              onclick={() => (album = { id: f.id, name: f.name, cover: f.cover_image || '' })}
            >
              <Icon name="link" size={14} />Share album
            </button>{/if}
          <button class="text-button" onclick={() => open(f)} aria-label={`Settings for ${f.name}`}>
            <Icon name="settings" size={14} />Settings
          </button><button
            class="text-button"
            disabled={!!archiveBusy}
            onclick={() => archive(f.id)}
            aria-label={`Download ${f.name} as ZIP`}
          >
            <Icon name={archiveBusy === f.id ? 'loader' : 'download'} size={14} />{archiveBusy ===
            f.id
              ? 'Preparing…'
              : 'ZIP'}
          </button>
        </div>
      </article>{/each}{:else}{#each visibleCollections as c}<article class="space-card">
        <button class="space-open" onclick={() => go('library', '', c.id)}>
          {#if c.cover}<img
              class="space-cover"
              src={`/t/${c.cover.split('.')[0]}.webp`}
              alt=""
            />{:else}<div class="space-symbol"><Icon name="collections" size={42} /></div>{/if}
          <div class="space-title">
            <h3>{c.name}</h3>
            {#if c.pinned}<Icon name="pin" size={14} />{/if}
          </div>
          <p>
            {c.description ||
              (c.rules ? 'Automatically collected from your library' : 'Images, brought together')}
          </p>
          <small>
            {c.count}
            {c.count === 1 ? 'image' : 'images'}{c.rules ? ' · Smart collection' : ''}
          </small>
        </button>
        <div class="space-actions">
          {#if canShare}<button
              class="text-button"
              aria-label={`Share ${c.name} as album`}
              onclick={() =>
                (album = { id: c.id, name: c.name, cover: c.cover?.split('.')[0] || '' })}
            >
              <Icon name="link" size={14} />Share album
            </button>{/if}
          <button class="text-button" onclick={() => open(c)} aria-label={`Settings for ${c.name}`}>
            <Icon name="settings" size={14} />Settings
          </button><button
            class="text-button"
            disabled={!!archiveBusy}
            onclick={() => archive(c.id)}
            aria-label={`Download ${c.name} as ZIP`}
          >
            <Icon name={archiveBusy === c.id ? 'loader' : 'download'} size={14} />{archiveBusy ===
            c.id
              ? 'Preparing…'
              : 'ZIP'}
          </button>
        </div>
      </article>{/each}{/if}
  <button class="space-create" onclick={() => open()}>
    <Icon name="plus" size={28} /><strong>
      Create a {isFolder ? 'folder' : 'collection'}
    </strong><span>{isFolder ? 'Give your ideas a home' : 'Find a new perspective'}</span>
  </button>
</div>
{#if isFolder && shared.length}<section class="shared-spaces">
    <h2>Shared with you</h2>
    <p>View and download images from these shared folders.</p>
    <div class="shared-folder-list">
      {#each shared as f}<button class="button" onclick={() => openShared(f.id)}>
          <Icon name={f.icon || 'folder'} /><span>
            {f.name}<small>{f.owner} · {f.count} images</small>
          </span>
        </button>{/each}
    </div>
  </section>{/if}
{#if sharedFolder}<Modal
    title={shared.find((f) => f.id === sharedFolder)?.name || 'Shared folder'}
    close={() => (sharedFolder = '')}
  >
    <div class="shared-image-grid">
      {#each sharedImages as image}<a href={direct(image)} target="_blank" rel="noreferrer">
          <img src={`/t/${image.id}.webp`} alt={image.title} /><span>{image.title}</span>
        </a>{/each}
    </div>
    {#if !sharedImages.length}<p class="modal-copy">No images on this page.</p>{/if}
    <div class="modal-actions">
      <button
        class="button"
        disabled={sharedPage === 0}
        onclick={() => openShared(sharedFolder, sharedPage - 1)}
      >
        Previous
      </button><button
        class="button"
        disabled={sharedImages.length < 100}
        onclick={() => openShared(sharedFolder, sharedPage + 1)}
      >
        Next
      </button>
    </div>
  </Modal>{/if}
{#if editing}<Modal
    title={`${id ? 'Make it your own' : 'Create a home'}`}
    subtitle={isFolder
      ? 'Folder details, defaults and access.'
      : 'A collection brings images together without duplicating them.'}
    close={() => (editing = false)}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
      class="space-form"
    >
      <label>Name<input required maxlength="120" bind:value={name} /></label><label>
        Description<textarea maxlength="2000" rows="2" bind:value={description}></textarea>
      </label>
      {#if isFolder}<div class="field-pair">
          <label>
            Parent folder<select use:customSelect={parent} bind:value={parent}>
              <option value="">Root</option>{#each folders.filter((f) => f.id !== id) as f}<option
                  value={f.id}
                >
                  {path(f)}
                </option>{/each}
            </select>
          </label><label>
            Folder icon<select use:customSelect={icon} bind:value={icon}>
              {#each ['folder', 'camera', 'image', 'code', 'star', 'heart', 'collections', 'brush'] as item}<option
                  value={item}
                >
                  {item}
                </option>{/each}
            </select>
          </label>
        </div>
        <div class="space-toggles">
          <label>Colour<input type="color" bind:value={color} /></label><label>
            <input type="checkbox" bind:checked={pinned} />Pin folder
          </label><label><input type="checkbox" bind:checked={favorite} />Favourite folder</label>
        </div>
      {:else}<div class="field-pair">
          <label>
            Collection type<select use:customSelect={smart} bind:value={smart}>
              <option value={false}>Handpicked images</option><option value={true}>
                Smart collection
              </option>
            </select>
          </label><label class="check-label">
            <input type="checkbox" bind:checked={pinned} />Pin collection
          </label>
        </div>
        {#if smart}<fieldset>
            <legend>Match every rule</legend>
            <div class="field-pair">
              <label>
                Search text<input maxlength="200" bind:value={ruleText} placeholder="Any text" />
              </label><label>
                Tag<input maxlength="40" bind:value={ruleTag} placeholder="Any tag" />
              </label><label>
                File format<select use:customSelect={ruleFormat} bind:value={ruleFormat}>
                  <option value="">
                    Any format
                  </option>{#each ['png', 'jpg', 'webp', 'gif'] as f}<option value={f}>
                      {f.toUpperCase()}
                    </option>{/each}
                </select>
              </label><label>
                Upload source<select use:customSelect={ruleSource} bind:value={ruleSource}>
                  <option value="">
                    Any source
                  </option>{#each ['Web', 'ShareX', 'API', 'URL', 'ZIP'] as source}<option>
                      {source}
                    </option>{/each}
                </select>
              </label><label>
                Minimum rating<select use:customSelect={ruleRating} bind:value={ruleRating}>
                  <option value={0}>Any rating</option>{#each [1, 2, 3, 4, 5] as n}<option
                      value={n}
                    >
                      {n} stars
                    </option>{/each}
                </select>
              </label><label>
                Minimum size (MB)<input type="number" min="0" step="0.1" bind:value={ruleSize} />
              </label><label>
                Uploaded from<input type="date" bind:value={ruleAfter} />
              </label><label>
                Within the last days<input
                  type="number"
                  min="1"
                  max="3650"
                  bind:value={ruleDays}
                  placeholder="Any time"
                />
              </label>
            </div>
            <p class="field-help">
              Membership updates automatically when images change or new images arrive.
            </p>
          </fieldset>{/if}{/if}
      <fieldset>
        <legend>Cover image</legend>
        <div class="cover-search">
          <input
            aria-label="Search cover images"
            placeholder="Search your library"
            bind:value={coverSearch}
          /><button type="button" class="button" onclick={loadCovers}>Search</button>
        </div>
        <div class="cover-choices">
          <button type="button" class:chosen={!cover} onclick={() => (cover = '')}>
            Automatic
          </button>{#each covers as image}<button
              type="button"
              class:chosen={cover === image.id}
              aria-label={`Use ${image.title} as cover`}
              onclick={() => (cover = image.id)}
            >
              <img src={`/t/${image.id}.webp`} alt="" />
            </button>{/each}
        </div>
      </fieldset>
      {#if isFolder}<fieldset>
          <legend>Uploads and retention</legend><label class="check-label">
            <input type="checkbox" bind:checked={useDefaults} />Set upload defaults for this folder
          </label>
          <p class="field-help">
            Child folders inherit these settings. Uploaders can turn off “Use folder defaults” for
            an individual upload or profile.
          </p>
          {#if useDefaults}<div class="field-pair">
              <label>
                Default visibility<select use:customSelect={visibility} bind:value={visibility}>
                  <option value="private">Private</option><option value="unlisted">
                    Unlisted
                  </option><option value="public">Public</option>
                </select>
              </label><label>
                Output format<select use:customSelect={format} bind:value={format}>
                  <option value="original">
                    Original format
                  </option>{#each ['png', 'jpg', 'webp', 'gif'] as f}<option value={f}>
                      {f.toUpperCase()}
                    </option>{/each}
                </select>
              </label><label>
                Quality<input type="number" min="1" max="100" required bind:value={quality} />
              </label><label>
                Duplicates<select use:customSelect={duplicates} bind:value={duplicates}>
                  <option value="keep">Keep both</option><option value="skip">
                    Use existing
                  </option><option value="reject">Reject</option>
                </select>
              </label>
            </div>
            <label>
              Automatic tags<input
                maxlength="1200"
                bind:value={tags}
                placeholder="work, screenshots"
              />
            </label><label>
              Filename pattern<input required maxlength="120" bind:value={filename} />
            </label>
            <div class="field-pair">
              <label>
                Expire new uploads after hours<input
                  type="number"
                  min="1"
                  max="8760"
                  bind:value={defaultExpiry}
                  placeholder="No expiration"
                />
              </label><label>
                Automatic collection<select
                  use:customSelect={defaultCollection}
                  bind:value={defaultCollection}
                >
                  <option value="">
                    No collection
                  </option>{#each collections.filter((c) => !c.rules) as c}<option value={c.id}>
                      {c.name}
                    </option>{/each}
                </select>
              </label>
            </div>
            <label class="check-label">
              <input type="checkbox" bind:checked={defaultRetain} />Retain private camera metadata
            </label>{/if}<label>
            Move images to trash after days<input
              type="number"
              min="1"
              max="3650"
              bind:value={retention}
              placeholder="Inherit parent, or keep indefinitely"
            />
          </label>
          <p class="field-help">
            Applies to existing and future images, including child folders, based on upload date.
            The shortest applicable retention wins. Trashed images follow the server’s trash
            retention policy.
          </p>
        </fieldset>{/if}
      {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
      <div class="modal-actions">
        {#if id}<button type="button" class="text-button danger" onclick={() => (removing = true)}>
            Delete {isFolder ? 'folder' : 'collection'}
          </button>{/if}<button type="button" class="button" onclick={() => (editing = false)}>
          Cancel
        </button><button class="button primary" disabled={busy}>
          {busy ? 'Saving…' : `Save ${isFolder ? 'folder' : 'collection'}`}
        </button>
      </div>
    </form>
    {#if isFolder && id && canShare}<section class="folder-sharing">
        <h3>People with access</h3>
        <p>
          Members can view and download current and future images in this folder and its
          descendants. Editing stays with you.
        </p>
        <form
          onsubmit={(e) => {
            e.preventDefault();
            access(email);
          }}
        >
          <input
            type="email"
            required
            aria-label="Account email for folder access"
            placeholder="name@example.com"
            bind:value={email}
          /><button class="button" disabled={busy}>Grant access</button>
        </form>
        {#each people as person}<div class="member-row">
            <span>{person.name}<small>{person.email}</small></span><button
              class="text-button"
              disabled={busy}
              onclick={() => access(person.email, true)}
            >
              Revoke
            </button>
          </div>{/each}
      </section>{/if}
  </Modal>{/if}
{#if removing}<Modal
    title={`Delete this ${isFolder ? 'folder' : 'collection'}?`}
    close={() => (removing = false)}
  >
    <p class="modal-copy">
      Your images stay in the library.{isFolder
        ? ' Child folders and upload profiles must be moved first. Shared-folder permissions will be revoked.'
        : ' Collection membership and automatic rules will be removed.'}
    </p>
    {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
    <div class="modal-actions">
      <button class="button" onclick={() => (removing = false)}>Cancel</button><button
        class="button danger"
        disabled={busy}
        onclick={remove}
      >
        Delete {isFolder ? 'folder' : 'collection'}
      </button>
    </div>
  </Modal>{/if}

{#if album}<AlbumDialog
    {kind}
    id={album.id}
    name={album.name}
    cover={album.cover}
    {toast}
    close={() => (album = null)}
  />{/if}

<style>
  .spaces-toolbar {
    display: flex;
    gap: 16px;
    justify-content: space-between;
    margin: 24px 0;
  }
  .spaces-search {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 420px;
    width: 100%;
    color: var(--muted);
  }
  .spaces-search input {
    min-width: 0;
  }
  .spaces-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 20px;
  }
  .space-card {
    border: 1px solid var(--line);
    border-radius: 14px;
    overflow: hidden;
    background: var(--surface);
    transition:
      transform 0.2s,
      border-color 0.2s;
  }
  .space-card:hover {
    border-color: var(--accent-ink, var(--accent));
    transform: translateY(-2px);
  }
  .space-open {
    width: 100%;
    text-align: left;
    padding: 18px;
  }
  .space-cover {
    width: calc(100% + 36px);
    height: 160px;
    object-fit: cover;
    margin: -18px -18px 18px;
  }
  .space-symbol {
    height: 100px;
    display: flex;
    align-items: center;
    color: var(--accent-ink, var(--accent));
  }
  .space-title {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .space-title h3 {
    margin: 0;
    flex: 1;
    font-size: 16px;
    overflow-wrap: anywhere;
  }
  .space-open p {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.6;
    min-height: 20px;
    overflow-wrap: anywhere;
  }
  .space-open small {
    font-size: 11px;
    color: var(--faint);
  }
  .space-actions {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 18px;
    border-top: 1px solid var(--line);
  }
  .space-create {
    min-height: 230px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    border: 1px dashed var(--line);
    border-radius: 14px;
    color: var(--muted);
  }
  .space-create span {
    font-size: 12px;
  }
  .space-form {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .space-form fieldset {
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 16px;
  }
  .space-form legend {
    font-size: 12px;
    color: var(--muted);
    padding: 0 6px;
  }
  .space-form fieldset > label {
    margin-top: 12px;
  }
  .space-toggles {
    display: flex;
    align-items: center;
    gap: 20px;
    flex-wrap: wrap;
  }
  .space-toggles label,
  .check-label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .space-toggles input[type='color'] {
    width: 48px;
    height: 34px;
    padding: 3px;
  }
  .space-form .field-help,
  .folder-sharing p {
    font-size: 12px;
    line-height: 1.6;
    color: var(--muted);
  }
  .cover-search {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
  }
  .cover-search input {
    min-width: 0;
  }
  .cover-choices {
    display: flex;
    gap: 8px;
    overflow: auto;
    padding: 4px;
  }
  .cover-choices button {
    flex: 0 0 58px;
    height: 58px;
    border: 1px solid var(--line);
    border-radius: 8px;
    overflow: hidden;
    font-size: 10px;
  }
  .cover-choices img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cover-choices button.chosen {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .folder-sharing {
    border-top: 1px solid var(--line);
    margin-top: 24px;
    padding-top: 18px;
  }
  .folder-sharing h3 {
    font-size: 15px;
  }
  .folder-sharing form {
    display: flex;
    gap: 8px;
  }
  .folder-sharing form input {
    min-width: 0;
  }
  .member-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
  }
  .member-row small,
  .shared-folder-list small {
    display: block;
    color: var(--faint);
    font-size: 11px;
    margin-top: 4px;
  }
  .shared-spaces {
    margin-top: 40px;
  }
  .shared-spaces h2 {
    font-size: 18px;
  }
  .shared-spaces p {
    color: var(--muted);
    font-size: 13px;
  }
  .shared-folder-list {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  .shared-folder-list .button {
    text-align: left;
  }
  .shared-image-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }
  .shared-image-grid a {
    min-width: 0;
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .shared-image-grid img {
    width: 100%;
    height: 110px;
    object-fit: cover;
    border-radius: 8px;
  }
  .shared-image-grid span {
    display: block;
    margin-top: 8px;
  }
  @media (max-width: 600px) {
    .spaces-toolbar {
      flex-direction: column;
    }
    .spaces-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 12px;
    }
    .space-open {
      padding: 12px;
    }
    .space-cover {
      width: calc(100% + 24px);
      margin: -12px -12px 12px;
      height: 110px;
    }
    .space-title h3 {
      font-size: 14px;
    }
    .space-actions {
      padding: 10px;
      gap: 6px;
    }
    .space-actions button {
      font-size: 11px;
    }
    .spaces-toolbar > .button {
      font-size: 11px;
    }
    .shared-image-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .folder-sharing form {
      flex-wrap: wrap;
    }
    .space-form .modal-actions {
      flex-wrap: wrap;
    }
  }
</style>
