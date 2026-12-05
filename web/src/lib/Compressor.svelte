<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from '#lib/Icon.svelte';
  import { customSelect } from '#lib/custom-select.ts';
  import { bytes } from '#lib/types.ts';
  import {
    compressFile,
    MAX_BATCH,
    MAX_FILE,
    outputName,
    presets,
    settingsFor,
    validateSettings,
    type CompressionResult
  } from '#lib/compression.ts';
  import { zipFiles } from '#lib/compression-codecs.ts';
  import { convertVideo, isVideo } from '#lib/video.ts';
  let { active = true }: { active?: boolean } = $props();
  type Item = {
    id: number;
    file: File;
    status: 'queued' | 'working' | 'done' | 'error' | 'cancelled';
    message: string;
    result?: CompressionResult;
    url?: string;
    original?: string;
    preset?: string;
  };
  let settings = $state(settingsFor('emoji'));
  let queue = $state<Item[]>([]);
  let busy = $state(false),
    zipping = $state(false),
    error = $state(''),
    dragging = $state(false);
  let selected = $state<number | null>(null),
    original = $state(false);
  let input: HTMLInputElement;
  let controls: HTMLFormElement;
  let previewVideo = $state<HTMLVideoElement>();
  $effect(() => { if (!active) previewVideo?.pause(); });
  let controller: AbortController | undefined;
  let nextId = 0;
  const preset = $derived(presets.find((p) => p.id === settings.preset)!);
  const fixed = $derived(!['custom', 'attachment'].includes(settings.preset));
  const completed = $derived(queue.filter((item) => item.result));
  const inputBytes = $derived(completed.reduce((n, item) => n + item.file.size, 0));
  const outputBytes = $derived(completed.reduce((n, item) => n + item.result!.blob.size, 0));
  const preview = $derived(queue.find((item) => item.id === selected && item.result));
  const progress = $derived(
    queue.length
      ? Math.round(
          (queue.filter((i) => i.status === 'done' || i.status === 'error').length / queue.length) *
            100
        )
      : 0
  );
  function release(item: Item) {
    if (item.url) URL.revokeObjectURL(item.url);
    if (item.original) URL.revokeObjectURL(item.original);
  }
  onDestroy(() => {
    controller?.abort();
    queue.forEach(release);
  });
  function add(files: File[]) {
    error = '';
    const problems: string[] = [];
    let total = queue.reduce((n, item) => n + item.file.size, 0);
    for (const file of files) {
      if (queue.length >= 50) {
        problems.push('A batch can contain up to 50 files.');
        break;
      }
      if (!file.size || file.size > MAX_FILE) {
        problems.push(`${file.name}: must be non-empty and at most 20 MiB.`);
        continue;
      }
      if (total + file.size > MAX_BATCH) {
        problems.push(`${file.name}: exceeds the 200 MiB batch budget.`);
        continue;
      }
      queue.push({ id: ++nextId, file, status: 'queued', message: 'Ready to compress' });
      total += file.size;
    }
    error = problems.slice(0, 4).join(' ');
  }
  function drop(e: DragEvent) {
    if (!active || !e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    dragging = false;
    if (!busy) add(Array.from(e.dataTransfer.files));
  }
  function paste(e: ClipboardEvent) {
    if (
      !active ||
      busy ||
      (e.target instanceof Element && e.target.closest('input, textarea, [contenteditable="true"]'))
    )
      return;
    const files = Array.from(e.clipboardData?.files || []);
    if (files.length) {
      e.preventDefault();
      add(files);
    }
  }
  function remove(id: number) {
    const item = queue.find((item) => item.id === id);
    if (item) release(item);
    queue = queue.filter((item) => item.id !== id);
  }
  function clear() {
    queue.forEach(release);
    queue = [];
    selected = null;
    error = '';
  }
  async function run(ids?: number[]) {
    if (busy) return;
    error = '';
    try {
      validateSettings(settings);
    } catch (e) {
      error = (e as Error).message;
      return;
    }
    busy = true;
    controller = new AbortController();
    const signal = controller.signal,
      snapshot = { ...settings };
    const targets = queue.filter((item) => !ids || ids.includes(item.id));
    for (const item of targets) {
      release(item);
      item.result = undefined;
      item.url = undefined;
      item.original = undefined;
      item.status = 'queued';
      item.message = 'Waiting';
    }
    try {
      for (const item of targets) {
        if (signal.aborted) break;
        item.status = 'working';
        item.message = 'Opening image';
        try {
          const result = await (isVideo(item.file) ? convertVideo : compressFile)(
            item.file,
            snapshot,
            signal,
            (message) => (item.message = message)
          );
          if (
            queue.reduce((n, i) => n + (i.result?.blob.size || 0), 0) + result.blob.size >
            MAX_BATCH
          )
            throw new Error(
              'Results reached the 200 MiB batch budget. Download and clear completed files first.'
            );
          item.result = result;
          item.url = URL.createObjectURL(result.blob);
          item.original = URL.createObjectURL(item.file);
          item.preset = presets.find((p) => p.id === snapshot.preset)?.name;
          item.status = 'done';
          item.message = result.fits ? 'Within target' : 'Over target';
          selected = item.id;
          original = false;
        } catch (e) {
          item.status = signal.aborted ? 'cancelled' : 'error';
          item.message = signal.aborted ? 'Cancelled — ready to retry' : (e as Error).message;
        }
      }
      if (signal.aborted)
        for (const item of targets.filter((i) => i.status === 'queued')) {
          item.status = 'cancelled';
          item.message = 'Cancelled — ready to retry';
        }
    } finally {
      busy = false;
      controller = undefined;
    }
  }
  function download(blob: Blob, name: string) {
    const url = URL.createObjectURL(blob),
      link = document.createElement('a');
    link.href = url;
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 10000);
  }
  async function downloadAll() {
    zipping = true;
    error = '';
    try {
      const files = completed.map((item, index) => ({
        name: outputName(item.file.name, item.result!.format, index),
        blob: item.result!.blob
      }));
      download(await zipFiles(files), 'luma-compressed.zip');
    } catch {
      error = 'Could not create the archive. Download individual results or use a smaller batch.';
    } finally {
      zipping = false;
    }
  }
</script>

<svelte:window
  ondrop={drop}
  onpaste={paste}
  ondragover={(e) => {
    if (active && e.dataTransfer?.types.includes('Files')) {
      e.preventDefault();
      dragging = true;
    }
  }}
  ondragleave={(e) => {
    if (!e.relatedTarget) dragging = false;
  }}
/>

<section class="compressor" aria-label="Image and GIF compressor">
  <header class="compressor-heading">
    <div>
      <div class="eyebrow">SMALLER FILES. SAME EXPRESSION.</div>
      <h1>Make room for your images.</h1>
      <p>
        Compress a single image or a whole batch. Ready for your next profile, reaction, or
        conversation.
      </p>
    </div>
    <span class="local-badge"><Icon name="shield" size={16} /> On your device</span>
  </header>
  <div class="presets" aria-label="Compression presets">
    {#each presets as p}<button
        class:chosen={settings.preset === p.id}
        aria-pressed={settings.preset === p.id}
        disabled={busy}
        onclick={() => (settings = settingsFor(p.id))}
      >
        <Icon name={p.icon} size={20} /><strong>{p.name}</strong><span>{p.summary}</span>
      </button>{/each}
  </div>
  <div class="preset-note">
    <Icon name="info" size={17} />
    <p>
      {preset.detail}
      {#if preset.source}<a href={preset.source} target="_blank" rel="noreferrer">
          Discord requirements
        </a><span class="checked">Checked 28 Nov 2026</span>{/if}
    </p>
  </div>
  <div class="workbench">
    <form
      class="controls"
      bind:this={controls}
      onsubmit={(e) => {
        e.preventDefault();
        void run();
      }}
    >
      <div class="section-title">
        <Icon name="sliders" />
        <h2>Export settings</h2>
      </div>
      <fieldset disabled={busy}>
        <label>
          Output format<select use:customSelect bind:value={settings.format} disabled={fixed}>
            <option value="auto">Automatic · keep animation</option><option value="webp">
              WebP · still image
            </option>
            <option value="jpeg">JPEG · still image</option><option value="png">
              PNG · still image
            </option>
            <option value="gif">GIF · animated or still</option><option value="apng">
              APNG · animated PNG
            </option>
          </select>
        </label>
        {#if fixed}<p class="hint">The preset chooses a compatible format for each file.</p>{/if}
        <div class="two">
          <label>
            Width (px)<input
              type="number"
              min="1"
              max="4096"
              step="1"
              bind:value={settings.width}
              disabled={fixed}
              required
            />
          </label>
          <label>
            Height (px)<input
              type="number"
              min="1"
              max="4096"
              step="1"
              bind:value={settings.height}
              disabled={fixed}
              required
            />
          </label>
        </div>
        <label>
          Image fit<select use:customSelect bind:value={settings.fit}>
            {#if !fixed}<option value="inside">Fit inside · no enlargement</option>{/if}
            <option value="contain">Pad · keep whole image</option><option value="cover">
              Crop · fill canvas
            </option>
          </select>
        </label>
        <div class="range-label">
          <label for="compress-quality">JPEG / WebP quality</label><span>{settings.quality}%</span>
        </div>
        <input
          id="compress-quality"
          type="range"
          min="10"
          max="100"
          bind:value={settings.quality}
          disabled={fixed || ['gif', 'png', 'apng'].includes(settings.format)}
        />
        <label>
          Target size (KiB)<input
            type="number"
            min="1"
            max="20480"
            step="1"
            bind:value={settings.targetKB}
            disabled={fixed}
            required
          />
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={settings.autoFit} /> Automatically try to fit the target
        </label>
        <p class="hint">
          May reduce quality, colors and frames. Custom exports may also shrink. Results are checked
          in bytes.
        </p>
        <details open>
          <summary>Animation &amp; colors</summary>
          <label class="check">
            <input type="checkbox" bind:checked={settings.animation} /> Keep animation
          </label>
          <div class="two">
            <label>
              Maximum FPS<input
                type="number"
                min="1"
                max="50"
                bind:value={settings.fps}
                disabled={!settings.animation}
                required
              />
            </label>
            <label>
              Palette colors<select use:customSelect bind:value={settings.colors}>
                <option value={256}>256 / full PNG</option><option value={128}>128</option><option
                  value={64}
                >
                  64
                </option><option value={32}>32</option><option value={16}>16</option>
              </select>
            </label>
          </div>
          <div class="two">
            <label>
              Clip start (sec)<input
                type="number"
                min="0"
                max="600"
                step="0.1"
                bind:value={settings.start}
                disabled={!settings.animation}
                required
              />
            </label>
            <label>
              Clip length (sec)<input
                type="number"
                min="0.1"
                max="30"
                step="0.1"
                bind:value={settings.duration}
                disabled={!settings.animation}
                required
              />
            </label>
          </div>
          <label class="check">
            <input type="checkbox" bind:checked={settings.loop} disabled={!settings.animation} /> Loop
            animation
          </label>
          <p class="hint">
            Stills ignore clip settings. GIF and reduced palettes use on/off transparency. Animated
            input requires current Chrome or Edge.
          </p>
        </details>
        <details>
          <summary>Background</summary>
          <label class="check">
            <input type="checkbox" bind:checked={settings.transparent} /> Preserve transparency
          </label>
          <label class="color-label">
            Background / JPEG matte<input type="color" bind:value={settings.background} />
          </label>
        </details>
      </fieldset>
      <p class="privacy">
        Files stay in this tab. Nothing is uploaded to Luma or Discord. Download results before
        closing or refreshing.
      </p>
    </form>
    <div class="batch">
      <div class="batch-heading">
        <div>
          <h2>Your batch <span>{queue.length} / 50</span></h2>
          <p>PNG, JPEG, WebP, GIF, APNG, MP4 &amp; WebM</p>
        </div>
        {#if queue.length}<button class="text-button" disabled={busy || zipping} onclick={clear}>
            Clear batch
          </button>{/if}
      </div>
      <input
        class="file-input"
        bind:this={input}
        aria-label="Choose images to compress"
        type="file"
        multiple
        accept="image/png,image/jpeg,image/webp,image/gif,image/apng,.apng,.mp4,.m4v,.webm"
        disabled={busy}
        onchange={() => {
          add(Array.from(input.files || []));
          input.value = '';
        }}
      />
      <button
        class="drop-zone"
        class:dragging
        class:compact={queue.length > 0}
        disabled={busy}
        onclick={() => input.click()}
      >
        <span class="drop-icon"><Icon name="upload" size={26} /></span>
        <strong>
          {dragging
            ? 'Drop your images here'
            : queue.length
              ? 'Add more images'
              : 'Drop a little. Or a whole lot.'}
        </strong>
        <span>Choose files, drag &amp; drop, or paste images</span><small>
          50 files · 20 MiB each · 200 MiB per batch
        </small>
      </button>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="batch-actions">
        <button
          class="button primary run"
          disabled={!queue.length || busy || zipping}
          onclick={() => run()}
        >
          <Icon name="minimize" />{completed.length
            ? 'Recompress all'
            : 'Compress all'}{queue.length ? ` (${queue.length})` : ''}
        </button>
        <button
          class="button mobile-settings"
          onclick={() => {
            controls.scrollIntoView({ block: 'start' });
            controls
              .querySelector<HTMLInputElement>('input:not(:disabled)')
              ?.focus({ preventScroll: true });
          }}
        >
          <Icon name="sliders" />Settings
        </button>
      </div>
      {#if busy}<button class="button run" onclick={() => controller?.abort()}>
          <Icon name="close" />Cancel compression
        </button>{/if}
      {#if queue.length}
        <div class="batch-summary">
          <span aria-live="polite">{completed.length} of {queue.length} complete</span>
          {#if completed.length}<strong>
              {bytes(inputBytes)} <span>→</span>
              {bytes(outputBytes)}
            </strong><span>
              {outputBytes <= inputBytes
                ? `${Math.round((1 - outputBytes / inputBytes) * 100)}% smaller`
                : 'Larger output'}
            </span>{/if}
        </div>
        {#if busy}<progress aria-label="Batch compression progress" value={progress} max="100"
          ></progress>{/if}
        <ul class="queue" aria-label="Compression queue">
          {#each queue as item (item.id)}<li class:selected={selected === item.id}>
              <button
                class="file-preview"
                disabled={!item.result}
                aria-label={`Preview ${item.file.name}`}
                onclick={() => {
                  selected = item.id;
                  original = false;
                }}
              >
                {#if item.url}<img src={item.url} alt="" />{:else}<Icon
                    name={item.status === 'working' ? 'loader' : 'image'}
                    size={23}
                  />{/if}
              </button>
              <div class="file-info">
                <strong title={item.file.name}>{item.file.name}</strong><span>
                  {bytes(item.file.size)}{#if item.result}
                    → {bytes(item.result.blob.size)} · {item.result.width} × {item.result.height} · {item.result.format.toUpperCase()}{/if}
                </span>
                <p
                  class:warning={item.status === 'error' || (item.result && !item.result.fits)}
                  aria-live="polite"
                >
                  {item.message}
                </p>
              </div>
              <div class="file-actions">
                {#if item.result}<button
                    class="icon-button"
                    aria-label={`Download ${item.file.name}`}
                    onclick={() =>
                      download(item.result!.blob, outputName(item.file.name, item.result!.format))}
                  >
                    <Icon name="download" />
                  </button>{/if}
                {#if item.status === 'error' || item.status === 'cancelled'}<button
                    class="icon-button"
                    disabled={busy}
                    aria-label={`Retry ${item.file.name}`}
                    onclick={() => run([item.id])}
                  >
                    <Icon name="reset" />
                  </button>{/if}
                <button
                  class="icon-button"
                  disabled={busy || zipping}
                  aria-label={`Remove ${item.file.name}`}
                  onclick={() => remove(item.id)}
                >
                  <Icon name="close" size={16} />
                </button>
              </div>
            </li>{/each}
        </ul>
        {#if completed.length}<button
            class="button download-all"
            disabled={busy || zipping}
            onclick={downloadAll}
          >
            <Icon name="download" />{zipping
              ? 'Building archive…'
              : `Download ${completed.length} results as ZIP`}
          </button>{/if}
      {:else}<div class="empty-note">
          <Icon name="collections" size={22} />
          <div>
            <strong>One setup. Every file.</strong>
            <p>Apply a preset to your whole batch, then download each result or one ZIP.</p>
          </div>
        </div>{/if}
      {#if preview?.result}
        <section class="preview" aria-label="Compression preview">
          <div class="preview-heading">
            <h2>Take a closer look</h2>
            <div class="comparison-toggle">
              <button
                class:chosen={original}
                aria-pressed={original}
                onclick={() => (original = true)}
              >
                Original
              </button><button
                class:chosen={!original}
                aria-pressed={!original}
                onclick={() => (original = false)}
              >
                Compressed
              </button>
            </div>
          </div>
          <div class="preview-image" class:avatar={preview.preset === 'Discord avatar'}>
            {#if original && isVideo(preview.file)}<video bind:this={previewVideo} controls src={preview.original}><track kind="captions" /></video>{:else}
            <img
              src={original ? preview.original : preview.url}
              alt={`${original ? 'Original' : 'Compressed'} ${preview.file.name}`}
            />
            {/if}
          </div>
          <div class="result-detail">
            <strong>
              {preview.preset} · {bytes(preview.result.blob.size)} / {bytes(preview.result.target)} target
            </strong>
            <p>
              {preview.result.frames} frame{preview.result.frames === 1 ? '' : 's'}{preview.result
                .duration
                ? ` · ${preview.result.duration.toFixed(2)} seconds`
                : ''}. Results reflect the settings used when compressed.
            </p>
            {#each preview.result.notes as note}<p>{note}</p>{/each}
          </div>
        </section>
      {/if}
    </div>
  </div>
</section>

<style>
  .compressor {
    max-width: 1440px;
    margin: 0 auto;
    padding-bottom: 36px;
  }
  .compressor-heading {
    display: flex;
    justify-content: space-between;
    align-items: start;
    gap: 24px;
    margin-bottom: 30px;
  }
  .eyebrow {
    color: var(--accent);
    font-size: 0.7rem;
    font-weight: 650;
    letter-spacing: 0.13em;
    margin: 4px 0 14px;
  }
  h1 {
    font-size: clamp(1.7rem, 2.5vw, 2.5rem);
    letter-spacing: -0.05em;
    font-weight: 580;
    margin: 0 0 12px;
  }
  p {
    color: var(--muted);
    line-height: 1.65;
    margin: 0;
  }
  .compressor-heading p {
    max-width: 620px;
    font-size: 0.95rem;
  }
  .local-badge {
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 8px;
    border: 1px solid var(--line);
    padding: 9px 12px;
    border-radius: 30px;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 10px;
  }
  .presets button {
    display: flex;
    flex-direction: column;
    align-items: start;
    text-align: left;
    gap: 12px;
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 17px 14px;
    background: var(--surface);
    min-width: 0;
  }
  .presets button:hover {
    background: var(--surface-hover);
  }
  .presets button.chosen {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, var(--surface));
  }
  .presets strong {
    font-size: 0.85rem;
    font-weight: 600;
  }
  .presets span {
    color: var(--muted);
    font-size: 0.75rem;
    line-height: 1.5;
    margin-top: -5px;
  }
  .preset-note {
    display: flex;
    gap: 10px;
    color: var(--muted);
    align-items: start;
    padding: 18px 0 24px;
  }
  .preset-note :global(svg) {
    flex-shrink: 0;
    margin-top: 3px;
  }
  .preset-note p {
    font-size: 0.82rem;
  }
  .preset-note a {
    color: var(--accent);
    text-decoration: underline;
    margin-left: 8px;
    white-space: nowrap;
  }
  .checked {
    margin-left: 8px;
    font-size: 0.75rem;
  }
  .workbench {
    display: grid;
    grid-template-columns: 310px minmax(0, 1fr);
    gap: 26px;
    align-items: start;
  }
  .controls {
    padding: 22px;
    border: 1px solid var(--line);
    background: var(--surface);
    border-radius: 14px;
  }
  h2 {
    margin: 0;
    font-size: 1rem;
    font-weight: 580;
    letter-spacing: -0.02em;
  }
  .section-title {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 22px;
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
    min-width: 0;
  }
  label {
    display: block;
    font-size: 0.85rem;
    margin-bottom: 15px;
  }
  label input:not([type='checkbox']),
  label :global(.custom-select) {
    margin-top: 8px;
  }
  select,
  input {
    font-size: 0.85rem;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 9px;
    line-height: 1.5;
  }
  .check input {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    accent-color: var(--accent);
  }
  .hint {
    font-size: 0.75rem;
    margin: -5px 0 16px;
  }
  .range-label {
    display: flex;
    justify-content: space-between;
    font-size: 0.8rem;
  }
  .range-label label {
    margin-bottom: 4px;
  }
  input[type='range'] {
    accent-color: var(--accent);
    padding: 0;
    margin: 4px 0 20px;
  }
  details {
    border-top: 1px solid var(--line);
    padding-top: 16px;
    margin-top: 16px;
  }
  summary {
    cursor: pointer;
    font-size: 0.85rem;
    font-weight: 550;
    margin-bottom: 16px;
  }
  .color-label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  input[type='color'] {
    width: 42px;
    height: 34px;
    padding: 3px;
  }
  .run {
    width: 100%;
    justify-content: center;
    margin-top: 16px;
  }
  .batch-actions {
    display: flex;
    gap: 10px;
    align-items: end;
  }
  .mobile-settings {
    display: none;
  }
  .privacy {
    font-size: 0.75rem;
    margin-top: 15px;
  }
  .batch {
    min-width: 0;
  }
  .batch-heading,
  .preview-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 18px;
  }
  .batch-heading h2 {
    font-size: 1.15rem;
  }
  .batch-heading h2 span {
    font-size: 0.8rem;
    color: var(--muted);
    margin-left: 10px;
  }
  .batch-heading p {
    font-size: 0.8rem;
    margin-top: 5px;
  }
  .text-button {
    font-size: 0.8rem;
    color: var(--muted);
    text-decoration: underline;
  }
  .file-input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    overflow: hidden;
  }
  .drop-zone {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 48px 20px;
    border: 1px dashed color-mix(in srgb, var(--accent) 40%, var(--line));
    border-radius: 14px;
    background: color-mix(in srgb, var(--accent) 3%, var(--bg));
  }
  .drop-zone.dragging,
  .drop-zone:hover {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, var(--bg));
  }
  .drop-icon {
    display: grid;
    place-items: center;
    width: 58px;
    height: 58px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 17px;
    color: var(--accent);
    margin-bottom: 12px;
  }
  .drop-zone strong {
    font-size: 1.1rem;
    font-weight: 550;
  }
  .drop-zone > span:not(.drop-icon) {
    color: var(--muted);
    font-size: 0.85rem;
  }
  .drop-zone small {
    color: var(--muted);
    font-size: 0.75rem;
  }
  .drop-zone.compact {
    padding: 20px;
    gap: 7px;
  }
  .drop-zone.compact .drop-icon {
    display: none;
  }
  .empty-note {
    display: flex;
    align-items: start;
    gap: 14px;
    color: var(--muted);
    padding: 28px 8px;
  }
  .empty-note strong {
    color: var(--text);
    font-size: 0.85rem;
    font-weight: 500;
  }
  .empty-note p {
    font-size: 0.85rem;
    margin-top: 6px;
    max-width: 380px;
  }
  .error,
  .warning {
    color: var(--danger);
  }
  .error {
    padding: 12px 0;
    font-size: 0.85rem;
  }
  .batch-summary {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    font-size: 0.8rem;
    color: var(--muted);
    padding: 22px 0 14px;
  }
  .batch-summary strong {
    color: var(--text);
    margin-left: auto;
    font-weight: 550;
  }
  .batch-summary strong span {
    color: var(--muted);
    padding: 0 5px;
  }
  progress {
    width: 100%;
    height: 5px;
    accent-color: var(--accent);
    margin-bottom: 12px;
  }
  .queue {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .queue li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--line);
    background: var(--surface);
    border-radius: 11px;
  }
  .queue li.selected {
    border-color: color-mix(in srgb, var(--accent) 55%, var(--line));
  }
  .file-preview {
    width: 52px;
    height: 52px;
    flex-shrink: 0;
    background: var(--input);
    border-radius: 8px;
    overflow: hidden;
    display: grid;
    place-items: center;
  }
  .file-preview img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .file-info {
    min-width: 0;
    flex: 1;
  }
  .file-info strong {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.85rem;
    font-weight: 550;
    margin-bottom: 5px;
  }
  .file-info span,
  .file-info p {
    font-size: 0.75rem;
    line-height: 1.55;
  }
  .file-info span {
    color: var(--muted);
  }
  .file-actions {
    display: flex;
    flex-shrink: 0;
    gap: 2px;
  }
  .file-actions button {
    width: 30px;
    height: 34px;
  }
  .download-all {
    margin-top: 16px;
    width: 100%;
    justify-content: center;
  }
  .preview {
    margin-top: 26px;
    border: 1px solid var(--line);
    border-radius: 14px;
    overflow: hidden;
  }
  .preview-heading {
    padding: 16px;
    margin: 0;
  }
  .comparison-toggle {
    display: flex;
    padding: 3px;
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .comparison-toggle button {
    font-size: 0.75rem;
    padding: 7px 10px;
    border-radius: 5px;
  }
  .comparison-toggle button.chosen {
    color: var(--accent-text);
    background: var(--accent);
  }
  .preview-image {
    display: grid;
    place-items: center;
    min-height: 220px;
    padding: 20px;
    background-color: var(--input);
    background-image: conic-gradient(
      var(--line-soft) 25%,
      transparent 0 50%,
      var(--line-soft) 0 75%,
      transparent 0
    );
    background-size: 20px 20px;
  }
  .preview-image img, .preview-image video {
    max-width: 100%;
    max-height: 280px;
    object-fit: contain;
  }
  .preview-image.avatar img {
    border-radius: 50%;
  }
  .result-detail {
    padding: 16px;
    font-size: 0.8rem;
  }
  .result-detail strong {
    font-weight: 550;
  }
  .result-detail p {
    margin-top: 7px;
    font-size: 0.75rem;
  }
  @media (max-width: 1200px) {
    .presets {
      grid-template-columns: repeat(3, 1fr);
    }
  }
  @media (max-width: 850px) {
    .workbench {
      grid-template-columns: 260px minmax(0, 1fr);
      gap: 16px;
    }
    .controls {
      padding: 16px;
    }
    .local-badge {
      display: none;
    }
  }
  @media (max-width: 680px) {
    .mobile-settings {
      display: flex;
    }
    .workbench {
      grid-template-columns: 1fr;
    }
    .batch {
      grid-row: 1;
    }
    .presets {
      grid-template-columns: repeat(2, 1fr);
    }
    .compressor-heading {
      margin-bottom: 22px;
    }
    .presets button {
      padding: 13px;
      gap: 9px;
    }
    .file-preview {
      width: 40px;
      height: 40px;
    }
    .queue li {
      gap: 8px;
      padding: 9px;
    }
    .preview-heading {
      flex-wrap: wrap;
    }
  }
</style>
