<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import {
    api,
    date,
    relative,
    saveFile,
    copy,
    type Profile,
    type Folder,
    type Collection,
    type RoutingRule
  } from './types';
  let {
    maxUploadMB = 20,
    folders,
    collections,
    refresh,
    toast
  }: {
    maxUploadMB?: number;
    folders: Folder[];
    collections: Collection[];
    refresh: () => void;
    toast: (v: string) => void;
  } = $props();
  let profiles = $state<Profile[]>([]);
  let tab = $state('profiles');
  let editing = $state<Profile | null>(null);
  let open = $state(false);
  let name = $state('');
  let folder = $state('');
  let collection = $state('');
  let visibility = $state('unlisted');
  let routing = $state('none');
  let tags = $state('');
  let expiry = $state('');
  let expiryAmount = $state<number | undefined>(7);
  let expiryUnit = $state('days');
  let retainMetadata = $state(false);
  let useFolderDefaults = $state(true);
  let outputFormat = $state('original');
  let videoGif = $state('fast');
  let lastTest = $state<{ url: string; conversion: number; ingest: number; total: number } | null>(null);
  let quality = $state(90);
  let filenamePattern = $state('{name}');
  let duplicates = $state('keep');
  let maxSize = $state(20);
  let urlKind = $state('direct');
  let domain = $state('');
  let domains = $state<{ id: string; hostname: string; kind: string; path_prefix: string }[]>([]);
  let rules = $state<RoutingRule[]>([]);
  let metadata = $state('{}');
  let busy = $state(false);
  let error = $state('');
  let exported = $state<Record<string, unknown> | null>(null);
  let confirm = $state<{ profile: Profile; action: 'rotate' | 'revoke' } | null>(null);
  let newFolder = $state('');
  let testing = $state(false);
  async function load() {
    try {
      profiles = await api<Profile[]>('/profiles');
      domains = await api<typeof domains>('/domains');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  onMount(load);
  function show(p: Profile | null) {
    editing = p;
    name = p?.name || '';
    folder = p?.folder_id || '';
    collection = p?.collection_id || '';
    visibility = p?.visibility || 'unlisted';
    routing = p?.date_routing || 'none';
    tags = p?.tags.join(', ') || '';
    const hours = p?.expires_hours;
    expiry = hours ? 'custom' : '';
    expiryUnit = hours && hours % 24 !== 0 ? 'hours' : 'days';
    expiryAmount = hours ? hours / (expiryUnit === 'days' ? 24 : 1) : 7;
    const extra = p?.options;
    retainMetadata = extra?.upload?.retain_metadata || false;
    useFolderDefaults = extra?.upload?.use_folder_defaults ?? true;
    outputFormat = extra?.upload?.format || 'original';
    videoGif = extra?.video_gif || 'fast';
    quality = extra?.upload?.quality || 90;
    filenamePattern = extra?.upload?.filename_pattern || '{name}';
    duplicates = extra?.upload?.duplicates || 'keep';
    maxSize = (p?.max_size || maxUploadMB * 1024 ** 2) / 1024 ** 2;
    urlKind = extra?.url_kind || 'direct';
    domain = extra?.domain_id || '';
    rules = structuredClone($state.snapshot(extra?.rules || []));
    metadata = JSON.stringify(extra?.metadata || {}, null, 2);
    error = '';
    open = true;
  }
  async function save() {
    busy = true;
    error = '';
    try {
      const expiryHours = expiry ? Number(expiryAmount) * (expiryUnit === 'days' ? 24 : 1) : null;
      if (
        expiryHours !== null &&
        (!Number.isInteger(expiryHours) || expiryHours < 1 || expiryHours > 8760)
      )
        throw new Error('Choose a whole number of hours or days, from 1 hour to 365 days.');
      const result = await api<{ sxcu?: Record<string, unknown> }>(
        `/profiles${editing ? '/' + editing.id : ''}`,
        editing ? 'PATCH' : 'POST',
        {
          name,
          folder_id: folder || null,
          collection_id: collection || null,
          visibility,
          date_routing: routing,
          tags: tags
            .split(',')
            .map((v) => v.trim())
            .filter(Boolean),
          expires_hours: expiryHours,
          max_size: Math.round(maxSize * 1024 ** 2),
          options: {
            video_gif: videoGif,
            upload: {
              format: outputFormat,
              quality,
              filename_pattern: filenamePattern,
              duplicates,
              retain_metadata: retainMetadata,
              use_folder_defaults: useFolderDefaults
            },
            rules,
            metadata: JSON.parse(metadata),
            url_kind: urlKind,
            domain_id: domain || null
          }
        }
      );
      open = false;
      if (result.sxcu) exported = result.sxcu;
      toast(
        editing
          ? 'Profile updated. Existing uploaders use the new destination.'
          : 'Upload profile created'
      );
      await load();
      refresh();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function action() {
    if (!confirm) return;
    busy = true;
    try {
      const p = confirm.profile;
      if (confirm.action === 'rotate') {
        const result = await api<{ sxcu: Record<string, unknown> }>(
          `/profiles/${p.id}/rotate`,
          'POST'
        );
        exported = result.sxcu;
        toast('Token rotated. Import your new configuration.');
      } else {
        await api(`/profiles/${p.id}`, 'DELETE');
        toast('Upload token revoked');
      }
      confirm = null;
      await load();
    } catch (e) {
      toast((e as Error).message);
    } finally {
      busy = false;
    }
  }
  async function addFolder() {
    try {
      const result = await api<{ id: string }>('/folders', 'POST', {
        name: newFolder,
        parent_id: folder || null
      });
      await refresh();
      folder = result.id;
      newFolder = '';
      toast('Destination folder created');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function test(file: File) {
    if (!exported) return;
    testing = true;
    try {
      const form = new FormData();
      for (const [key, value] of Object.entries(
        (exported.Arguments || {}) as Record<string, string>
      ))
        form.append(key, value);
      form.append('file', file);
      const response = await fetch('/api/v1/upload', {
        method: 'POST',
        headers: exported.Headers as Record<string, string>,
        body: form
      });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error);
      lastTest = { url: data.url, conversion: data.timings?.conversion_ms || 0, ingest: data.timings?.ingest_ms || 0, total: data.timings?.total_ms || 0 };
      toast(`Test upload succeeded${data.folder ? ' → ' + data.folder : ''}`);
      load();
      refresh();
    } catch (e) {
      toast((e as Error).message);
    } finally {
      testing = false;
    }
  }
</script>

<div class="page-heading">
  <div class="eyebrow">CAPTURE. UPLOAD. DONE.</div>
  <div class="heading-row">
    <div>
      <h1>Meet your new workflow<span>.</span></h1>
      <p>From a screenshot to a shareable link, without missing a beat.</p>
    </div>
    <button class="button primary" onclick={() => show(null)}>
      <Icon name="plus" />New profile
    </button>
  </div>
</div>
<div class="page-tabs">
  {#each [['profiles', 'Upload profiles'], ['recordings', 'Recordings & speed'], ['guide', 'Setup guide'], ['api', 'API reference']] as [key, label]}<button
      class:active={tab === key}
      onclick={() => (tab = key)}
    >
      {label}{#if key === 'profiles'}<span class="count">{profiles.length}</span>{/if}
    </button>{/each}
</div>
{#if tab === 'profiles'}<div class="integration-banner">
    <div class="integration-mark"><Icon name="camera" size={32} /></div>
    <div>
      <h3>Your screenshots, on autopilot.</h3>
      <p>
        Each profile has its own token, destination and defaults.<br />Change the folder here.
        ShareX takes care of the rest.
      </p>
    </div>
    <div class="integration-flow">
      <span><Icon name="monitor" />Capture</span><i></i><span><Icon name="cloud" />Luma</span><i
      ></i><span><Icon name="link" />Share</span>
    </div>
  </div>
  <div class="section-heading page-section-heading">
    <h3>Your upload profiles</h3>
    <span class="muted">{profiles.filter((p) => !p.revoked_at).length} active</span>
  </div>
  {#if !profiles.length}<div class="empty-state">
      <div class="empty-art"><Icon name="camera" size={38} /></div>
      <h3>A faster way to share.</h3>
      <p>
        Create your first upload profile and connect ShareX<br />to your personal image library.
      </p>
      <button class="button primary" onclick={() => show(null)}>
        <Icon name="plus" />Create a profile
      </button>
    </div>{:else}<div class="profile-grid">
      {#each profiles as p}<article class="profile-card">
          <div class="section-heading">
            <div class="profile-icon"><Icon name="camera" size={22} /></div>
            <span class="status-pill" class:revoked={!!p.revoked_at}>
              {p.revoked_at ? 'Revoked' : 'Active'}
            </span>
          </div>
          <h3>{p.name}</h3>
          <div class="profile-route">
            <Icon name="folder" size={16} />{folders.find((f) => f.id === p.folder_id)?.name ||
              'Library root'}{#if p.date_routing !== 'none'}<span>
                / {p.date_routing === 'year'
                  ? 'YYYY'
                  : p.date_routing === 'month'
                    ? 'YYYY / MM'
                    : 'YYYY / MM / DD'}
              </span>{/if}
          </div>
          <div class="profile-stats">
            <div><strong>{p.upload_count.toLocaleString()}</strong><span>Uploads</span></div>
            <div><strong>{p.visibility}</strong><span>Visibility</span></div>
          </div>
          <p class="profile-last">
            <Icon name="clock" size={13} />{p.last_used_at
              ? 'Last used ' + relative(p.last_used_at)
              : 'Ready for your first upload'}
          </p>
          <div class="profile-actions">
            <button class="button small" onclick={() => show(p)}>
              <Icon name="settings" size={14} />Configure
            </button><button
              class="icon-button"
              aria-label={`Rotate and export ${p.name}`}
              title="Rotate token & export"
              onclick={() => (confirm = { profile: p, action: 'rotate' })}
            >
              <Icon name="download" size={17} />
            </button>{#if !p.revoked_at}<button
                class="icon-button danger-text"
                aria-label={`Revoke ${p.name}`}
                onclick={() => (confirm = { profile: p, action: 'revoke' })}
              >
                <Icon name="unlink" size={17} />
              </button>{/if}
          </div>
        </article>{/each}
    </div>{/if}
{:else if tab === 'recordings'}<section class="panel">
    <div class="eyebrow">RECORD → UPLOAD → GIF LINK</div>
    <h2>Less waiting. Smaller recordings.</h2>
    <p>Send an H.264 MP4 directly to your Luma custom file uploader. Luma converts it to a looping GIF before returning the final link. Audio is removed. The source MP4 is not stored by this upload path.</p>
    <div class="recording-presets">
      {#each [['Fast GIF', '480px · 10 FPS', 'Fixed palette, lowest conversion work. Best for quick screen captures.'], ['Balanced GIF', '640px · 15 FPS', 'Per-frame colors for clearer UI and smoother motion.'], ['Detail GIF', '800px · 20 FPS', 'More detail and frames; larger files and longer processing.']] as [name, size, description]}
        <article><h3>{name}</h3><strong>{size}</strong><p>{description}</p></article>
      {/each}
    </div>
    <p>Choose a preset under your profile’s Processing & links settings. Recording limits: 30 seconds, 20 MiB or the lower profile limit, H.264 MP4. Record only the region you need. Existing GIF uploads also work.</p>
    <p>Import the latest configuration and select it for <strong>File uploader</strong> as well as Image uploader. Use Direct image for the final GIF URL; choose Unlisted only when anyone with the link should be able to view it. Private links require sign-in.</p>
    <h3>Find where the time goes</h3>
    <p>The upload response separates conversion, ingest/storage and total server time. Local recording and network transfer add to the end-to-end wait. Test a recording from the exported configuration dialog to see its timings here.</p>
    {#if lastTest}<div class="recording-presets" aria-label="Last test timings">
      <article><h3>Convert</h3><strong>{(lastTest.conversion / 1000).toFixed(2)}s</strong></article>
      <article><h3>Validate & store</h3><strong>{(lastTest.ingest / 1000).toFixed(2)}s</strong></article>
      <article><h3>Total server time</h3><strong>{(lastTest.total / 1000).toFixed(2)}s</strong></article>
    </div>{/if}
    {#if lastTest}<label>Last test link<input readonly value={lastTest.url} onclick={(e) => e.currentTarget.select()} /></label><button class="button" onclick={() => copy(lastTest!.url).then(() => toast('Link copied')).catch(() => toast('Select the link to copy it manually'))}>Copy test link</button>{/if}
  </section>
{:else if tab === 'guide'}<div class="guide-layout">
    <section class="panel">
      <h2>From first capture to first link.</h2>
      <div class="guide-step">
        <span><Icon name="plus" /></span>
        <div>
          <h3>Create an upload profile</h3>
          <p>
            Choose a destination folder, visibility, tags and expiration. Nested destinations and
            automatic date folders are supported.
          </p>
        </div>
      </div>
      <div class="guide-step">
        <span><Icon name="download" /></span>
        <div>
          <h3>Download your configuration</h3>
          <p>
            Save the .sxcu file when you create your profile. It includes a secret upload token;
            store it securely. Exporting again rotates the token.
          </p>
        </div>
      </div>
      <div class="guide-step">
        <span><Icon name="monitor" /></span>
        <div>
          <h3>Import into ShareX</h3>
          <p>
            Double-click the .sxcu file, accept the import, then choose it under Destinations →
            Image uploader → Custom image uploader.
          </p>
        </div>
      </div>
      <div class="guide-step">
        <span><Icon name="check" /></span>
        <div>
          <h3>Take a screenshot</h3>
          <p>
            ShareX uploads to your folder and copies a direct image URL. Use Unlisted visibility for
            links that open without signing in.
          </p>
        </div>
      </div>
      <a
        class="button"
        href="https://getsharex.com/docs/custom-uploader.html"
        target="_blank"
        rel="noreferrer"
      >
        <Icon name="open" />ShareX documentation
      </a>
    </section>
    <aside class="panel guide-note">
      <Icon name="shield" size={28} />
      <h3>One profile. One key.</h3>
      <p>
        Tokens are stored as hashes and only shown when created or rotated. Revoking a token
        immediately stops further uploads with it.
      </p>
      <p>
        Folder routing happens on your server. You can change a destination without touching your
        ShareX installation.
      </p>
    </aside>
  </div>
{:else}<section class="panel api-doc">
    <span class="pill"><Icon name="code" size={14} /> REST API · v1</span>
    <h2>Fits right into your tools.</h2>
    <p>
      Use the same upload profile with cURL, scripts or any multipart HTTP client. Tokens can upload
      only; library management requires a signed-in session.
    </p>
    <div class="code-header">
      <span>cURL</span><button
        class="text-button"
        onclick={async () => {
          await navigator.clipboard.writeText(
            `curl -H "Authorization: Bearer YOUR_PROFILE_TOKEN" -F "file=@screenshot.png" ${location.origin}/api/v1/upload`
          );
          toast('Example copied');
        }}
      >
        <Icon name="copy" size={14} />Copy
      </button>
    </div>
    <pre><code
        >curl -H "Authorization: Bearer YOUR_PROFILE_TOKEN" \
  -F "file=@screenshot.png" \
  {typeof location !== 'undefined' ? location.origin : ''}/api/v1/upload</code
      ></pre>
    <h3>The response</h3>
    <pre><code
        >{JSON.stringify(
          {
            success: true,
            id: 'image-id',
            url: 'https://your-domain/i/image-id.png',
            viewer_url: 'https://your-domain/view/image-id',
            thumbnail_url: 'https://your-domain/t/image-id.webp',
            deletion_url: null,
            filename: 'screenshot.png',
            folder: 'Screenshots',
            size: 284721,
            width: 1920,
            height: 1080
          },
          null,
          2
        )}</code
      ></pre>
    <p class="form-hint">
      Illustrative response schema. Your real response contains the uploaded image's metadata.
    </p>
    <a class="button" href="/api/v1/openapi.json" target="_blank">
      <Icon name="code" />OpenAPI specification
    </a>
  </section>{/if}
{#if open}<Modal
    title={editing ? 'Configure upload profile' : 'A new shortcut to sharing'}
    subtitle="Your preferences, applied to every upload."
    close={() => (open = false)}
    wide
    class="upload-profile-modal"
  >
    <form
      class="profile-form"
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <div class="profile-body">
        <section class="profile-section" aria-labelledby="profile-basics-heading">
          <div class="profile-section-title">
            <Icon name="folder" size={18} />
            <div>
              <h3 id="profile-basics-heading">Save & organize</h3>
              <p>A home for every capture.</p>
            </div>
          </div>
          <label>
            Profile name<input
              required
              maxlength="120"
              bind:value={name}
              placeholder="e.g. Development screenshots"
            />
          </label>
          <div class="form-grid">
            <label>
              Destination folder<select use:customSelect={folder} bind:value={folder}>
                <option value="">Library root</option>{#each folders as f}<option value={f.id}>
                    {f.name}
                  </option>{/each}
              </select>
            </label><label>
              Date folders<select use:customSelect={routing} bind:value={routing}>
                <option value="none">No date folders</option><option value="year">
                  Year /
                </option><option value="month"> Year / Month / </option><option value="monthname">
                  Year / Month name /
                </option><option value="day"> Year / Month / Day / </option>
              </select>
            </label>
          </div>
          <div class="inline-create">
            <input
              aria-label="New subfolder name"
              bind:value={newFolder}
              placeholder="New subfolder name"
            /><button class="button" type="button" disabled={!newFolder.trim()} onclick={addFolder}>
              <Icon name="folderplus" />Create
            </button>
          </div>
        </section>
        <section class="profile-section" aria-labelledby="profile-sharing-heading">
          <div class="profile-section-title">
            <Icon name="shield" size={18} />
            <div>
              <h3 id="profile-sharing-heading">Access & defaults</h3>
              <p>Choose who can see your uploads.</p>
            </div>
          </div>
          <div class="form-grid">
            <label>
              Visibility<select use:customSelect={visibility} bind:value={visibility}>
                <option value="unlisted">Unlisted · anyone with link</option><option
                  value="private"
                >
                  Private · sign-in required
                </option><option value="public">Public</option>
              </select>
            </label><label>
              ShareX auto-delete<select use:customSelect={expiry} bind:value={expiry}>
                <option value="">Off</option><option value="custom">After a custom duration</option>
              </select>
            </label>
          </div>
          {#if expiry}
            <div class="form-grid">
              <label>
                Delete after<input
                  type="number"
                  min="1"
                  max={expiryUnit === 'days' ? 365 : 8760}
                  step="1"
                  required
                  bind:value={expiryAmount}
                />
              </label>
              <label>
                Duration unit<select use:customSelect={expiryUnit} bind:value={expiryUnit}>
                  <option value="days">Days</option><option value="hours">Hours</option>
                </select>
              </label>
            </div>
          {/if}
          <p class="form-hint expiry-note">
            Applies only to new uploads using this profile’s token. Dashboard uploads and existing
            images are unchanged. Use a dedicated screenshot profile. Expired images move to Trash;
            permanent cleanup follows the instance’s retention policy. Folder defaults can apply
            when off; folder retention still applies.
          </p>
          {#if expiry}<p class="form-hint expiry-note">
              This duration takes priority over folder expiry defaults. Identical uploads get a
              separate expiring entry when “Use existing image” is selected, preserving the original
              image.
            </p>{/if}
          <div class="form-grid">
            <label>
              Default tags<input bind:value={tags} placeholder="screenshots, work" />
            </label><label>
              Collection<select use:customSelect={collection} bind:value={collection}>
                <option value="">No collection</option>{#each collections as c}<option value={c.id}>
                    {c.name}
                  </option>{/each}
              </select>
            </label>
          </div>
        </section>
        <details class="profile-advanced">
          <summary>
            <span class="profile-section-icon"><Icon name="sliders" size={18} /></span><span
              class="profile-summary-text"
            >
              <strong>Processing & links</strong><small>Format, filenames and delivery</small>
            </span><span class="profile-chevron"><Icon name="down" size={16} /></span>
          </summary>
          <div class="profile-details-body">
            <div class="form-grid">
              <label>
                Output format<select use:customSelect={outputFormat} bind:value={outputFormat}>
                  <option value="original">Original format</option><option value="png">
                    PNG
                  </option><option value="jpg">JPG</option><option value="webp">
                    WebP · lossless
                  </option><option value="gif">GIF</option>
                </select>
              </label>
              <label class="profile-quality">
                <span>JPEG quality <span class="quality-value">{quality}%</span></span>
                <div class="quality-control">
                  <input
                    aria-label="JPEG quality"
                    type="range"
                    min="1"
                    max="100"
                    bind:value={quality}
                  />
                </div>
                <small>Used when an upload is saved as JPEG.</small>
              </label>
              <label>
                Recording conversion<select use:customSelect={videoGif} bind:value={videoGif}>
                  <option value="fast">Fast GIF · 480px / 10 FPS</option>
                  <option value="balanced">Balanced GIF · 640px / 15 FPS</option>
                  <option value="detail">Detail GIF · 800px / 20 FPS</option>
                  <option value="disabled">Disabled · reject MP4</option>
                </select><small>H.264 MP4 up to 30 seconds. Recordings always become GIFs.</small>
              </label>
              <label>
                Filename pattern<input maxlength="120" bind:value={filenamePattern} />
                <span class="filename-tokens" aria-label="Available filename placeholders">
                  {#each ['name', 'id', 'date', 'time', 'year', 'month', 'day'] as token}<code>
                      {`{${token}}`}
                    </code>{/each}
                </span>
              </label>
              <label>
                Upload limit in MB<input
                  type="number"
                  min="0.001"
                  max={maxUploadMB}
                  step="0.001"
                  required
                  bind:value={maxSize}
                />
              </label>
              <label>
                Identical images<select use:customSelect={duplicates} bind:value={duplicates}>
                  <option value="keep">Keep another library entry</option><option value="skip">
                    Use existing image and its settings
                  </option><option value="reject">Reject duplicate</option>
                </select>
              </label>
              <label>
                Returned link<select
                  use:customSelect={urlKind}
                  bind:value={urlKind}
                  onchange={() => (domain = '')}
                >
                  <option value="direct">Direct image · recommended</option><option value="short">
                    Short image link
                  </option><option value="viewer"> Image viewer page </option>
                </select>
              </label>
              <label class="profile-full-width">
                Delivery domain<select
                  use:customSelect={domain}
                  bind:value={domain}
                  disabled={urlKind === 'viewer'}
                >
                  <option value="">
                    Primary application
                  </option>{#each domains.filter((d) => d.kind === (urlKind === 'short' ? 'short' : 'image')) as d}<option
                      value={d.id}
                    >
                      {d.hostname} · {d.path_prefix}
                    </option>{/each}
                </select>
              </label>
            </div>
            {#if domain}<p class="settings-note">
                Public delivery domains do not use account cookies. Private images keep their
                primary application URL.
              </p>{/if}
          </div>
        </details>
        <details class="profile-advanced">
          <summary>
            <span class="profile-section-icon"><Icon name="folderplus" size={18} /></span><span
              class="profile-summary-text"
            >
              <strong>Automatic routing</strong><small>
                Send matching uploads to a different folder
              </small>
            </span><span class="profile-rule-count">{rules.length}</span><span
              class="profile-chevron"
            >
              <Icon name="down" size={16} />
            </span>
          </summary>
          <div class="profile-details-body">
            <p class="form-hint">
              The first matching rule chooses the destination. Date folders are then added. Use *
              for any text and ? for a single character.
            </p>
            {#each rules as rule, index}<fieldset class="routing-rule">
                <legend>Rule {index + 1}</legend>
                <div class="form-grid">
                  <label>
                    Match<select use:customSelect={rule.kind} bind:value={rule.kind}>
                      <option value="mime">Detected MIME type</option><option value="filename">
                        Original filename
                      </option><option value="metadata">Explicit metadata field</option>
                    </select>
                  </label>
                  <label>
                    Pattern<input
                      required
                      maxlength="120"
                      bind:value={rule.pattern}
                      placeholder={rule.kind === 'mime' ? 'image/gif' : 'Screenshot-*.png'}
                    />
                  </label>
                  {#if rule.kind === 'metadata'}<label>
                      Metadata field<input
                        required
                        maxlength="40"
                        bind:value={rule.key}
                        placeholder="project"
                      />
                    </label>{/if}
                  <label>
                    Route to folder<select
                      use:customSelect={rule.folder_id}
                      bind:value={rule.folder_id}
                    >
                      <option value={null}>Library root</option>{#each folders as f}<option
                          value={f.id}
                        >
                          {f.name}
                        </option>{/each}
                    </select>
                  </label>
                  <label>
                    Subfolder path<input
                      maxlength="2048"
                      bind:value={rule.subpath}
                      placeholder={'Screenshots/{year}/{month_name}'}
                    />
                  </label>
                </div>
                <button
                  type="button"
                  class="text-button danger-text"
                  onclick={() => rules.splice(index, 1)}
                >
                  Remove rule
                </button>
              </fieldset>{/each}
            <button
              type="button"
              class="button small"
              disabled={rules.length >= 20}
              onclick={() =>
                rules.push({
                  kind: 'mime',
                  pattern: 'image/gif',
                  key: '',
                  folder_id: folder || null,
                  subpath: ''
                })}
            >
              <Icon name="plus" size={15} />Add routing rule
            </button>
            <div class="profile-metadata">
              <label class="metadata-label">
                Uploader metadata<textarea
                  rows="4"
                  maxlength="4096"
                  bind:value={metadata}
                  spellcheck="false"></textarea>
              </label>
              <p class="form-hint">
                Optional JSON string fields sent by the exported uploader, such as {`{"project":"work"}`}.
                ShareX does not automatically provide app or project information. Changing these
                fields requires exporting a new configuration.
              </p>
            </div>
          </div>
        </details>
        <div class="profile-preferences">
          <label class="profile-check">
            <input type="checkbox" bind:checked={useFolderDefaults} /><span>
              <strong>Use folder defaults</strong><small>
                Include settings inherited from parent folders.
              </small>
            </span>
          </label>
          <label class="profile-check">
            <input type="checkbox" bind:checked={retainMetadata} /><span>
              <strong>Keep private camera metadata</strong><small>
                Retain camera details and location for your account.
              </small>
            </span>
          </label>
        </div>
        <div class="profile-safe-note">
          <Icon name="shield" />
          <p>Delivered files never include private camera metadata.</p>
        </div>
        {#if error}<div class="inline-error" role="alert">{error}</div>{/if}
      </div>
      <div class="profile-footer">
        <span>Up to {maxUploadMB} MB per upload</span>
        <div class="profile-footer-actions">
          <button class="button" type="button" onclick={() => (open = false)}>Cancel</button><button
            class="button primary"
            disabled={busy}
          >
            {busy ? 'Saving…' : editing ? 'Save profile' : 'Create & export'}
          </button>
        </div>
      </div>
    </form>
  </Modal>{/if}
{#if exported}<Modal
    title="Your workflow is ready."
    subtitle="Save this configuration now. Your secret token is only shown once."
    close={() => (exported = null)}
  >
    <div class="export-art"><Icon name="check" size={32} /></div>
    <button
      class="button primary full"
      onclick={() => saveFile(JSON.stringify(exported, null, 2), 'luma.sxcu')}
    >
      <Icon name="download" />Download ShareX configuration
    </button>
    <p class="form-hint">
      Double-click the .sxcu file to import it into ShareX. It grants upload access; keep it
      private.
    </p>
    <div class="control-section">
      <h4>Try a real upload</h4>
      <p class="form-hint">
        Choose an image or H.264 MP4 recording to verify your new profile. The result will appear in its configured
        folder.
      </p>
      <label class="button full">
        <Icon name={testing ? 'loader' : 'upload'} class={testing ? 'spin' : ''} />{testing
          ? 'Testing…'
          : 'Choose a test image or MP4'}<input
          class="visually-hidden"
          type="file"
          accept="image/*,.mp4,.m4v"
          disabled={testing}
          onchange={(e) => {
            if (e.currentTarget.files?.[0]) test(e.currentTarget.files[0]);
          }}
        />
      </label>
    </div>
  </Modal>{/if}
{#if confirm}<Modal
    title={confirm.action === 'rotate' ? 'Rotate this upload token?' : 'Revoke this upload token?'}
    close={() => (confirm = null)}
  >
    <p class="modal-copy">
      {confirm.action === 'rotate'
        ? 'Existing ShareX configurations will stop working. Download and import the new configuration after rotation.'
        : 'This profile will stop accepting uploads immediately. Existing images will remain in your library.'}
    </p>
    <div class="modal-actions">
      <button class="button" onclick={() => (confirm = null)}>Cancel</button><button
        class="button danger"
        disabled={busy}
        onclick={action}
      >
        {confirm.action === 'rotate' ? 'Rotate & export' : 'Revoke token'}
      </button>
    </div>
  </Modal>{/if}

<style>
  .recording-presets { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(220px, 100%), 1fr)); gap: 16px; margin: 24px 0; }
  .recording-presets article { padding: 20px; border: 1px solid var(--line); border-radius: 12px; }
  .recording-presets strong { display: block; color: var(--accent-ink); margin: 10px 0; }
  :global(.modal.upload-profile-modal) {
    width: min(100%, 720px);
    display: flex;
    flex-direction: column;
    padding: 0;
    overflow: hidden;
    background: var(--surface);
  }
  :global(.upload-profile-modal > .modal-header) {
    flex-shrink: 0;
    margin: 0;
    padding: 24px 28px 20px;
    border-bottom: 1px solid var(--line);
  }
  :global(.upload-profile-modal > .modal-header p) {
    margin-top: 5px;
  }
  :global(.upload-profile-modal > .modal-header .icon-button) {
    margin: -4px -8px 0 0;
  }
  .profile-form {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .profile-body {
    padding: 24px 28px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  .profile-section {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .profile-section + .profile-section {
    border-top: 1px solid var(--line);
    padding-top: 24px;
  }
  .profile-section-title {
    display: flex;
    align-items: center;
    gap: 12px;
    color: var(--accent-ink, var(--accent));
  }
  .profile-section-title h3 {
    margin: 0;
    font-size: 14px;
    color: var(--text);
    font-weight: 600;
  }
  .profile-section-title p {
    margin: 4px 0 0;
    font-size: 12px;
    color: var(--muted);
  }
  .profile-form .form-grid {
    margin: 0;
    gap: 20px 16px;
    align-items: start;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .profile-form label {
    margin: 0;
    min-width: 0;
    color: var(--muted);
    font-size: 13px;
  }
  .profile-form input:not([type='checkbox']):not([type='range']),
  .profile-form :global(.custom-select-trigger) {
    min-height: 44px;
  }
  .profile-form .inline-create {
    margin: -6px 0 0;
    gap: 8px;
  }
  .profile-form .inline-create input {
    margin: 0;
  }
  .profile-form .inline-create .button {
    flex-shrink: 0;
    font-size: 13px;
  }
  .profile-advanced {
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--input);
  }
  .profile-advanced + .profile-advanced {
    margin-top: -12px;
  }
  .profile-advanced summary {
    list-style: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 18px;
    cursor: pointer;
    border-radius: 12px;
  }
  .profile-advanced summary::-webkit-details-marker {
    display: none;
  }
  .profile-advanced summary:hover {
    background: var(--surface-hover);
  }
  .profile-advanced summary:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -3px;
  }
  .profile-section-icon {
    display: flex;
    flex-shrink: 0;
    color: var(--muted);
  }
  .profile-summary-text {
    flex: 1;
    min-width: 0;
  }
  .profile-summary-text strong {
    display: block;
    font-size: 14px;
    font-weight: 550;
    color: var(--text);
  }
  .profile-summary-text small {
    display: block;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
    margin-top: 4px;
  }
  .profile-chevron {
    display: flex;
    color: var(--muted);
    transition: transform 0.15s;
  }
  .profile-advanced[open] .profile-chevron {
    transform: rotate(180deg);
  }
  .profile-rule-count {
    font-size: 12px;
    min-width: 25px;
    text-align: center;
    padding: 3px 7px;
    border: 1px solid var(--line);
    border-radius: 6px;
    color: var(--muted);
  }
  .profile-details-body {
    border-top: 1px solid var(--line);
    padding: 20px 18px;
  }
  .profile-full-width {
    grid-column: 1 / -1;
  }
  .profile-quality > span {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .quality-value {
    color: var(--accent-ink, var(--accent));
    font-variant-numeric: tabular-nums;
  }
  .quality-control {
    height: 44px;
    display: flex;
    align-items: center;
    padding: 0 3px;
    margin-top: 8px;
  }
  .profile-form .quality-control input {
    min-height: 4px;
    height: 4px;
    margin: 0;
  }
  .profile-quality small {
    display: block;
    font-size: 12px;
    color: var(--faint);
    line-height: 1.6;
  }
  .filename-tokens {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 8px;
  }
  .filename-tokens code {
    padding: 2px 5px;
    font-size: 11px;
    color: var(--muted);
    border: 1px solid var(--line);
    border-radius: 4px;
  }
  .profile-form .form-hint {
    font-size: 12px !important;
    margin: 0 0 18px;
    line-height: 1.7;
  }
  .routing-rule {
    min-width: 0;
    padding: 18px 14px 14px;
    margin: 20px 0;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--surface);
  }
  .routing-rule legend {
    font-size: 12px;
    padding: 0 6px;
    color: var(--muted);
  }
  .routing-rule .text-button {
    margin-top: 16px;
    min-height: 32px;
    font-size: 12px;
  }
  .profile-metadata {
    margin-top: 24px;
    padding-top: 20px;
    border-top: 1px solid var(--line);
  }
  .profile-metadata textarea {
    font-family: ui-monospace, monospace;
    font-size: 13px;
    line-height: 1.7;
  }
  .profile-metadata .form-hint {
    margin: 10px 0 0;
  }
  .profile-preferences {
    display: grid;
    gap: 18px;
  }
  .profile-check {
    display: flex;
    align-items: start;
    gap: 12px;
    cursor: pointer;
  }
  .profile-check input {
    width: 16px;
    height: 16px;
    min-height: 16px;
    margin: 3px 0 0;
    flex-shrink: 0;
    accent-color: var(--accent);
  }
  .profile-check strong {
    display: block;
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
  }
  .profile-check small {
    display: block;
    font-size: 12px;
    color: var(--muted);
    margin-top: 4px;
    line-height: 1.6;
  }
  .profile-safe-note {
    display: flex;
    align-items: start;
    gap: 9px;
    color: var(--muted);
  }
  .profile-safe-note :global(svg) {
    flex-shrink: 0;
    width: 15px;
    margin-top: 2px;
  }
  .profile-safe-note p {
    margin: 0;
    font-size: 12px;
    line-height: 1.6;
  }
  .profile-footer {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    border-top: 1px solid var(--line);
    padding: 18px 28px;
    background: var(--surface);
  }
  .profile-footer > span {
    font-size: 12px;
    color: var(--muted);
  }
  .profile-footer-actions {
    display: flex;
    gap: 8px;
    margin-left: auto;
  }
  @media (max-width: 600px) {
    :global(.upload-profile-modal > .modal-header) {
      padding: 20px;
    }
    .profile-body {
      padding: 20px;
      gap: 22px;
    }
    .profile-form .form-grid {
      grid-template-columns: minmax(0, 1fr);
      gap: 18px;
    }
    .profile-advanced summary {
      padding: 16px 14px;
      gap: 10px;
    }
    .profile-details-body {
      padding: 18px 14px;
    }
    .profile-footer {
      padding: 14px 20px;
    }
    .profile-footer > span {
      width: 100%;
    }
    .profile-footer-actions {
      width: 100%;
    }
    .profile-footer-actions .button {
      flex: 1;
      min-height: 44px;
    }
  }
</style>
