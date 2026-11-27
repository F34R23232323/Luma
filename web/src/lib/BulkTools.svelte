<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onDestroy } from 'svelte';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import { api, bytes, type Media } from './types';
  let {
    images,
    close,
    changed,
    toast,
    canUpload = true
  }: {
    images: Media[];
    close: () => void;
    changed: () => void;
    toast: (s: string) => void;
    canUpload?: boolean;
  } = $props();
  type Job = {
    image: Media;
    state: 'waiting' | 'running' | 'done' | 'error';
    progress: number;
    error: string;
    session?: string;
    result?: { id: string; size: number };
    filename: string;
  };
  let mode = $state('convert'),
    format = $state('webp'),
    quality = $state(80),
    pattern = $state('{name}-{n}');
  let clearDescriptions = $state(false),
    confirmed = $state(false),
    busy = $state(false),
    stopping = $state(false),
    started = $state(false),
    error = $state('');
  let jobs = $state<Job[]>([]);
  const completed = $derived(jobs.filter((j) => j.state === 'done').length);
  const failures = $derived(jobs.filter((j) => j.state === 'error').length);
  const rename = (image: Media, index: number) =>
    pattern
      .replaceAll('{name}', image.filename.replace(/\.[^.]+$/, ''))
      .replaceAll('{n}', String(index + 1).padStart(3, '0'))
      .replaceAll('{id}', image.id);
  const selectedFormat = $derived(mode === 'compress' ? 'jpg' : format);
  async function response<T>(res: Response): Promise<T> {
    const result = await res.json();
    if (!res.ok) throw new Error(result.error || 'The operation could not be completed.');
    return result;
  }
  async function copy(job: Job) {
    let offset = 0;
    if (job.session) {
      const status = await api<{ offset: number; result?: { id: string; size: number } }>(
        `/uploads/${job.session}`
      );
      if (status.result) {
        job.result = status.result;
        return;
      }
      offset = status.offset;
    }
    const res = await fetch(`/api/v1/images/${job.image.id}/preview`);
    if (!res.ok) {
      await response(res);
      return;
    }
    const blob = await res.blob();
    if (!job.session) {
      const created = await api<{ id: string }>('/uploads', 'POST', {
        filename: job.filename,
        size: blob.size,
        options: {
          folder: job.image.folder_id,
          visibility: job.image.visibility,
          tags: job.image.tags,
          format: selectedFormat,
          quality,
          duplicates: 'keep',
          use_folder_defaults: false,
          retain_metadata: false,
          expires_hours: job.image.expires_at
            ? Math.max(
                1,
                Math.ceil((new Date(job.image.expires_at).getTime() - Date.now()) / 3600000)
              )
            : null
        }
      });
      job.session = created.id;
    }
    for (; offset < blob.size; offset += 1048576) {
      await response(
        await fetch(`/api/v1/uploads/${job.session}`, {
          method: 'PATCH',
          headers: { 'Content-Type': 'application/octet-stream', 'Upload-Offset': String(offset) },
          body: blob.slice(offset, offset + 1048576)
        })
      );
      job.progress = Math.min(90, Math.round(((offset + 1048576) / blob.size) * 90));
    }
    job.result = await api(`/uploads/${job.session}/complete`, 'POST');
  }
  async function run() {
    error = '';
    if (!started) {
      if (
        mode === 'rename' &&
        (!pattern.trim() ||
          pattern.length > 120 ||
          /[\/\\\x00-\x1f]/.test(pattern) ||
          /[{}]/.test(
            pattern.replaceAll('{name}', '').replaceAll('{n}', '').replaceAll('{id}', '')
          ))
      ) {
        error = 'Use a filename pattern with {name}, {n} or {id}, without slashes.';
        return;
      }
      if (mode === 'metadata' && !confirmed) {
        error = 'Confirm the metadata removal before continuing.';
        return;
      }
      jobs = images.map((image, index) => ({
        image,
        state: 'waiting',
        progress: 0,
        error: '',
        filename:
          mode === 'rename'
            ? `${rename(image, index)}.${image.extension}`
            : `${image.filename.replace(/\.[^.]+$/, '')}-${mode === 'compress' ? 'compressed' : 'converted'}.${selectedFormat}`
      }));
      started = true;
    }
    busy = true;
    stopping = false;
    for (const job of jobs) {
      if (stopping) break;
      if (job.state === 'done') continue;
      job.state = 'running';
      job.error = '';
      try {
        if (mode === 'rename')
          await api(`/images/${job.image.id}`, 'PATCH', {
            filename: job.filename,
            title: job.filename.replace(/\.[^.]+$/, '')
          });
        else if (mode === 'metadata')
          await api(`/images/${job.image.id}`, 'PATCH', {
            clear_metadata: true,
            ...(clearDescriptions ? { description: '', tags: [] } : {})
          });
        else await copy(job);
        job.state = 'done';
        job.progress = 100;
      } catch (e) {
        job.state = 'error';
        job.error = (e as Error).message;
      }
    }
    busy = false;
    changed();
    toast(
      `${completed} of ${jobs.length} images completed${failures ? ` · ${failures} need attention` : ''}`
    );
  }
  function leave() {
    if (busy) {
      stopping = true;
      return;
    }
    for (const job of jobs)
      if (job.session && job.state !== 'done')
        api(`/uploads/${job.session}`, 'DELETE').catch(() => {});
    close();
  }
  function preventExit(event: BeforeUnloadEvent) {
    if (busy) {
      event.preventDefault();
      event.returnValue = '';
    }
  }
  onDestroy(() => {
    stopping = true;
  });
</script>

<svelte:window onbeforeunload={preventExit} />
<Modal title="Bulk image tools" subtitle={`${images.length} selected images`} close={leave} wide>
  <div class="bulk-tools">
    {#if !started}
      <div class="bulk-options" role="group" aria-label="Bulk action">
        {#each [['convert', 'Convert', 'image'], ['compress', 'Compress', 'sliders'], ['rename', 'Rename', 'text'], ['metadata', 'Remove metadata', 'shield']] as [id, label, icon]}<button
            class:active={mode === id}
            disabled={!canUpload && ['convert', 'compress'].includes(id)}
            onclick={() => (mode = id)}
          >
            <Icon name={icon} size={20} />{label}
          </button>{/each}
      </div>
      {#if mode === 'convert' || mode === 'compress'}
        <p class="bulk-note">
          Create a new copy of each image in its current folder, with the same visibility and tags.
          Copies use your storage quota. Originals and existing links remain available. Share
          restrictions and collection memberships do not transfer.
        </p>
        <div class="bulk-fields">
          {#if mode === 'convert'}<label>
              Output format<select use:customSelect={format} bind:value={format}>
                <option value="webp">WebP · lossless</option><option value="png">
                  PNG · lossless
                </option><option value="jpg">JPG</option><option value="gif">
                  GIF · 256 colours
                </option>
              </select>
            </label>{:else}<div>
              <strong>Smaller JPG copies</strong>
              <p class="form-hint">
                Lossy compression suits photographs. Transparency is flattened; actual savings
                depend on the image. Animated files cannot be converted to JPG.
              </p>
            </div>{/if}
          {#if selectedFormat === 'jpg'}<label>
              JPG quality<input type="range" min="1" max="100" bind:value={quality} /><span>
                {quality}%
              </span>
            </label>{/if}
        </div>
        <p class="form-hint">
          Images run one at a time. Keep this page open. Animation is retained in GIF/PNG outputs;
          unsupported conversions produce an individual error. Copies use an expiry rounded up to
          the next hour when the original expires.
        </p>
      {:else if mode === 'rename'}
        <label>Filename pattern<input maxlength="120" bind:value={pattern} /></label>
        <p class="form-hint">
          Use {'{name}'} for the current name, {'{n}'} for a three-digit sequence and {'{id}'} for the
          image ID. File extensions and direct URLs stay stable. Titles are updated to match.
        </p>
        <ul class="bulk-preview">
          {#each images.slice(0, 4) as image, i}<li>
              <span>{image.filename}</span><Icon name="right" size={15} /><strong>
                {rename(image, i)}.{image.extension}
              </strong>
            </li>{/each}
        </ul>
      {:else}
        <div class="bulk-warning">
          <Icon name="shield" size={24} />
          <div>
            <strong>Remove saved private metadata</strong>
            <p>
              Clear retained camera/EXIF details, original upload names, OCR text, colour palettes
              and similarity hashes, including saved version metadata. These images will no longer
              be analyzed by background jobs. Dimensions, file hashes and storage records remain
              necessary to serve your files. Image bytes were already stripped of embedded metadata
              at upload.
            </p>
          </div>
        </div>
        <label class="bulk-check">
          <input type="checkbox" bind:checked={clearDescriptions} /> Also remove descriptions and tags
        </label><label class="bulk-check">
          <input type="checkbox" bind:checked={confirmed} /> I understand that removed metadata cannot
          be restored here
        </label>
      {/if}
    {:else}
      <div class="bulk-summary" aria-live="polite">
        <strong>{completed} / {jobs.length} completed</strong><span>
          {busy
            ? stopping
              ? 'Finishing the current image…'
              : 'Working through your images…'
            : failures
              ? `${failures} failed. You can retry them below.`
              : completed === jobs.length
                ? 'All done.'
                : 'Paused. Continue when you are ready.'}
        </span>
      </div>
      <progress value={completed} max={jobs.length} aria-label="Bulk progress"></progress>
      <div class="bulk-jobs">
        {#each jobs as job}<div class="bulk-job">
            <Icon
              name={job.state === 'done' ? 'check' : job.state === 'error' ? 'error' : 'image'}
              size={18}
            />
            <div>
              <strong>{job.image.filename}</strong><span>
                {job.error ||
                  (job.state === 'done'
                    ? job.result
                      ? `${bytes(job.image.size)} → ${bytes(job.result.size)} · new copy`
                      : job.filename
                    : job.state === 'running'
                      ? `Processing · ${job.progress}%`
                      : 'Waiting')}
              </span>
            </div>
            {#if job.result}<a
                href={`/view/${job.result.id}`}
                target="_blank"
                rel="noreferrer"
                aria-label={`Open copy of ${job.image.filename}`}
              >
                <Icon name="open" size={16} />
              </a>{/if}
          </div>{/each}
      </div>
    {/if}
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    <div class="bulk-actions">
      <button class="button" onclick={leave}>
        {busy ? 'Stop after this image' : 'Close'}
      </button>{#if !started || completed < jobs.length}<button
          class="button primary"
          disabled={busy ||
            (!canUpload && ['convert', 'compress'].includes(mode)) ||
            (mode === 'metadata' && !confirmed)}
          onclick={run}
        >
          {started
            ? 'Continue / retry remaining'
            : mode === 'metadata'
              ? 'Remove metadata'
              : mode === 'rename'
                ? 'Rename images'
                : 'Create copies'}
        </button>{/if}
    </div>
  </div>
</Modal>

<style>
  .bulk-tools {
    display: grid;
    gap: 20px;
  }
  .bulk-options {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }
  .bulk-options button {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-direction: column;
    gap: 8px;
    padding: 15px 8px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--input);
    font-size: 12px;
    color: var(--muted);
  }
  .bulk-options button.active {
    color: var(--accent-ink, var(--accent));
    border-color: var(--accent-ink, var(--accent));
    background: #b7a1ff0a;
  }
  .bulk-note {
    font-size: 13px;
    line-height: 1.7;
    color: var(--muted);
    margin: 0;
  }
  .bulk-fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .bulk-tools label {
    display: grid;
    gap: 10px;
    font-size: 13px;
  }
  .bulk-tools input,
  .bulk-tools :is(select, :global(.custom-select-trigger)) {
    width: 100%;
    min-width: 0;
  }
  .bulk-check {
    display: flex !important;
    gap: 10px !important;
    align-items: center;
    font-size: 12px !important;
    line-height: 1.5;
  }
  .bulk-check input {
    width: 16px;
    flex-shrink: 0;
  }
  .bulk-warning {
    display: flex;
    gap: 16px;
    background: #b7a1ff08;
    border: 1px solid var(--line);
    padding: 20px;
    border-radius: 12px;
  }
  .bulk-warning :global(svg) {
    color: var(--accent-ink, var(--accent));
    flex-shrink: 0;
  }
  .bulk-warning p {
    font-size: 12px;
    line-height: 1.7;
    color: var(--muted);
    margin-bottom: 0;
  }
  .bulk-warning strong {
    font-size: 14px;
  }
  .bulk-preview {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 12px;
  }
  .bulk-preview li {
    display: grid;
    grid-template-columns: 1fr 20px 1fr;
    gap: 10px;
    font-size: 12px;
    align-items: center;
    overflow-wrap: anywhere;
  }
  .bulk-preview span {
    color: var(--muted);
  }
  .bulk-summary {
    display: grid;
    gap: 8px;
  }
  .bulk-summary span {
    color: var(--muted);
    font-size: 13px;
  }
  progress {
    width: 100%;
    height: 5px;
    accent-color: var(--accent-ink, var(--accent));
  }
  .bulk-jobs {
    max-height: 330px;
    overflow: auto;
  }
  .bulk-job {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 15px 0;
    border-bottom: 1px solid var(--line);
  }
  .bulk-job > div {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 7px;
    overflow-wrap: anywhere;
  }
  .bulk-job strong {
    font-size: 13px;
  }
  .bulk-job span {
    font-size: 12px;
    color: var(--muted);
    line-height: 1.5;
  }
  .bulk-actions {
    display: flex;
    gap: 12px;
    justify-content: space-between;
    border-top: 1px solid var(--line);
    padding-top: 20px;
  }
  .bulk-actions button {
    white-space: normal;
  }
  @media (max-width: 600px) {
    .bulk-options {
      grid-template-columns: repeat(2, 1fr);
    }
    .bulk-fields {
      grid-template-columns: 1fr;
    }
    .bulk-warning {
      padding: 15px;
    }
    .bulk-preview li {
      grid-template-columns: 1fr 18px 1fr;
    }
  }
</style>
