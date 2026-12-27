<script lang="ts">
  import { onDestroy } from 'svelte';
  import { customSelect } from './custom-select';
  import { convertVideo, GifSizeError } from './video';
  import { mp4FrameRate } from './video-rate';
  import Icon from './Icon.svelte';
  import { settingsFor, type CompressionResult } from './compression';
  import { fileContent, type WorkspaceFile } from './files';
  import { bytes, copy } from './types';
  import { downloadBlob, uploadStudio } from './studio';
  let {
    active = true,
    incoming = null,
    takeLinkRequest = () => false,
    canUpload = false,
    canShare = false,
    refresh = async () => {},
    editFrame = () => {}
  }: {
    active?: boolean;
    incoming?: WorkspaceFile | null;
    takeLinkRequest?: (file: WorkspaceFile) => boolean;
    canUpload?: boolean;
    canShare?: boolean;
    refresh?: () => Promise<void>;
    editFrame?: (file: File) => void;
  } = $props();
  let file = $state.raw<File | null>(null),
    result = $state.raw<CompressionResult | null>(null);
  let url = $state(''),
    output = $state(''),
    error = $state(''),
    status = $state(''),
    busy = $state(false);
  let start = $state(0),
    duration = $state(3),
    fps = $state(30),
    width = $state(1920),
    colors = $state(256),
    loop = $state(true);
  let controller = $state.raw<AbortController>();
  let loading = $state(false);
  let reading = $state(false);
  const opening = $derived(loading || reading);
  let player = $state<HTMLVideoElement>();
  let mode = $state<'gif' | 'apng' | 'frame'>('gif');
  let elapsed = $state(0);
  let sourceDuration = $state(0);
  let sourceWidth = $state(0),
    sourceHeight = $state(0);
  let sourceFps = $state<number | null>(null);
  let pendingLink = false;
  let encodedWith = $state('');
  let retryEdge = $state(0);
  const currentSettings = $derived(
    JSON.stringify([mode, start, duration, width, fps, colors, loop])
  );
  const reusable = $derived(result?.format === 'gif' && encodedWith === currentSettings);
  const sourceEdge = $derived(Math.min(4096, Math.max(sourceWidth, sourceHeight)));
  const sourceRate = $derived(Math.min(50, Number((sourceFps ?? 30).toFixed(3))));
  const clipSeconds = $derived(
    Math.min(duration || 0, sourceDuration ? Math.max(0, sourceDuration - start) : duration || 0)
  );
  const scale = $derived(Math.min(1, width / Math.max(1, sourceWidth, sourceHeight)));
  let previewing = $state(false);
  let savedLink = $state('');
  const plannedFrames = $derived(
    mode === 'frame'
      ? 1
      : Math.max(1, (mode === 'gif' ? Math.round : Math.ceil)(clipSeconds * (fps || 0)))
  );
  function preset(name: 'source' | 'fast' | 'balanced' | 'detail') {
    [width, fps, colors] =
      name === 'source'
        ? [sourceEdge || 1920, sourceRate, 256]
        : name === 'fast'
          ? [320, 8, 64]
          : name === 'balanced'
            ? [480, 10, 128]
            : [640, 15, 256];
    error = '';
  }
  async function metadata(video: HTMLVideoElement) {
    const selected = file;
    if (!selected || video !== player) return;
    sourceDuration = Number.isFinite(video.duration) ? video.duration : 0;
    sourceWidth = video.videoWidth;
    sourceHeight = video.videoHeight;
    duration = Math.max(0.1, Math.min(30, sourceDuration || 3));
    const rate = await mp4FrameRate(selected).catch(() => null);
    if (selected !== file || video !== player) return;
    sourceFps = rate;
    preset('source');
    reading = false;
    if (pendingLink) {
      pendingLink = false;
      if (sourceDuration > 30) {
        error = 'Pick up to 30 seconds to share. Nothing has been uploaded.';
      } else if (active) void quickLink();
    }
  }
  function usePlayhead() {
    if (player) start = Math.min(600, Math.round(player.currentTime * 10) / 10);
  }
  async function previewClip() {
    if (!player) return;
    if (
      !Number.isFinite(start) ||
      !Number.isFinite(duration) ||
      start < 0 ||
      start >= sourceDuration ||
      duration <= 0
    ) {
      error = 'Choose a valid start time and clip length before previewing.';
      return;
    }
    player.currentTime = start;
    previewing = true;
    try {
      await player.play();
    } catch {
      previewing = false;
    }
  }
  $effect(() => {
    if (!active) player?.pause();
  });
  function clearResult() {
    if (output) URL.revokeObjectURL(output);
    output = '';
    result = null;
    retryEdge = 0;
    savedLink = '';
    elapsed = 0;
  }
  function choose(next: File, share = false) {
    if (busy) return;
    error = '';
    status = '';
    if (!next.size || next.size > 20 * 1024 * 1024) {
      error = 'Choose a video up to 20 MiB.';
      return;
    }
    if (!/\.(mp4|m4v|webm)$/i.test(next.name)) {
      error = 'Choose an MP4, M4V or WebM video.';
      return;
    }
    if (url) URL.revokeObjectURL(url);
    clearResult();
    pendingLink = share;
    reading = true;
    sourceFps = null;
    sourceWidth = sourceHeight = 0;
    file = next;
    url = URL.createObjectURL(next);
    start = 0;
    sourceDuration = 0;
    previewing = false;
  }
  $effect(() => {
    if (!incoming) return;
    const selected = incoming;
    const cancel = new AbortController();
    loading = true;
    error = '';
    status = `Opening ${selected.filename}…`;
    void fetch(fileContent(selected.id), { cache: 'no-store', signal: cancel.signal })
      .then(async (r) => {
        if (!r.ok) throw new Error('Could not load the private video.');
        const blob = await r.blob();
        if (!cancel.signal.aborted)
          choose(
            new File([blob], selected.filename, { type: selected.mime }),
            takeLinkRequest(selected)
          );
      })
      .catch((e) => {
        if (!cancel.signal.aborted) error = e.message;
      })
      .finally(() => {
        if (!cancel.signal.aborted) loading = false;
      });
    return () => cancel.abort();
  });
  onDestroy(() => {
    controller?.abort();
    if (url) URL.revokeObjectURL(url);
    if (output) URL.revokeObjectURL(output);
  });
  async function convert(still = false) {
    if (!file || busy || opening) return;
    busy = true;
    error = '';
    clearResult();
    controller = new AbortController();
    const key = currentSettings;
    const began = performance.now();
    try {
      const settings = {
        ...settingsFor('custom'),
        start,
        duration,
        fps,
        width: Math.min(width, sourceWidth || width),
        height: Math.min(width, sourceHeight || width),
        fit: 'inside' as const,
        format: still ? ('png' as const) : mode === 'apng' ? ('apng' as const) : ('gif' as const),
        animation: !still,
        colors: still ? 256 : colors,
        loop,
        autoFit: false
      };
      const encoded = await convertVideo(
        file,
        settings,
        controller.signal,
        (message) => (status = message)
      );
      result = encoded;
      encodedWith = key;
      elapsed = (performance.now() - began) / 1000;
      output = URL.createObjectURL(encoded.blob);
      status = still
        ? 'Frame ready to edit.'
        : `${encoded.format.toUpperCase()} ready. The original video is unchanged.`;
    } catch (e) {
      error = (e as Error).message;
      if (e instanceof GifSizeError) retryEdge = e.suggestedEdge;
      status = '';
    } finally {
      busy = false;
      controller = undefined;
    }
  }
  async function quickLink() {
    if (!canUpload || !canShare || busy || opening || !file || mode !== 'gif') return;
    if (!reusable) await convert();
    if (result?.format === 'gif' && encodedWith === currentSettings && active) await save(true);
  }
  async function save(share = false) {
    if (!result || !file || busy || !canUpload) return;
    if (share && !canShare) return;
    if (share && savedLink) {
      error = '';
      try {
        await copy(savedLink);
        status = 'Link copied.';
      } catch {
        error = 'Could not copy. Select the link instead.';
      }
      return;
    }
    busy = true;
    error = '';
    try {
      const saved = await uploadStudio(
        result.blob,
        file.name.replace(/\.[^.]+$/, '') + '-clip',
        result.format === 'apng' ? 'png' : result.format,
        share ? 'unlisted' : 'private',
        (n) => (status = `Saving ${n}%`)
      );
      status = share
        ? 'Saved unlisted. Anyone with the link can view it.'
        : 'Saved privately to the image library.';
      if (share) {
        savedLink = new URL(saved.url, location.origin).href;
        try {
          await copy(savedLink);
          status = 'Unlisted link copied. Anyone with the link can view it.';
        } catch {
          error = 'Saved successfully. Select the link to copy it manually.';
        }
      }
      void refresh().catch(() => {});
    } catch (e) {
      error = (e as Error).message;
      status = '';
    } finally {
      busy = false;
    }
  }
  function drop(e: DragEvent) {
    if (!active || opening) return;
    e.preventDefault();
    e.stopPropagation();
    const f = e.dataTransfer?.files[0];
    if (f) choose(f);
  }
</script>

<section
  class="video-studio"
  aria-label="Video editor"
  ondrop={drop}
  ondragover={(e) => {
    if (active) e.preventDefault();
  }}
>
  <header>
    <div>
      <h1>Video &amp; GIF editor</h1>
      <p>Share a silent loop, trim a clip or capture a frame.</p>
    </div>
    <label class="button">
      Open video<input
        aria-label="Choose video to edit"
        type="file"
        accept=".mp4,.m4v,.webm"
        disabled={busy || opening}
        onchange={(e) => {
          const f = e.currentTarget.files?.[0];
          if (f) choose(f);
          e.currentTarget.value = '';
        }}
      />
    </label>
  </header>
  <div class="video-layout">
    <div class="stage">
      {#if file}<div class="file-title">
          {file.name}
          <span>
            {bytes(file.size)}{#if sourceWidth}
              · {sourceWidth} × {sourceHeight}{sourceFps
                ? ` · ${Number(sourceFps.toFixed(2))} FPS`
                : ''} · {sourceDuration.toFixed(2)}s{/if}
          </span>
        </div>
        {#key url}
          <video
            bind:this={player}
            controls
            preload="metadata"
            src={url}
            onloadedmetadata={(event) => void metadata(event.currentTarget)}
            onerror={() => {
              reading = false;
              pendingLink = false;
              error = 'Could not open this video. Try an H.264 MP4 or WebM.';
            }}
            ontimeupdate={() => {
              if (previewing && player && player.currentTime >= start + duration) {
                player.pause();
                previewing = false;
              }
            }}
          >
            <track kind="captions" />
          </video>{/key}{:else}<div class="empty">
          <span>▷</span>
          <h2>Drop a video to start</h2>
          <p>Drop an MP4 or WebM here, or open a video from the media library.</p>
        </div>{/if}
    </div>
    <form
      class="controls"
      onsubmit={(e) => {
        e.preventDefault();
        void convert(mode === 'frame');
      }}
    >
      <div class="page-tabs" aria-label="Video output tools">
        {#each [['gif', 'GIF'], ['apng', 'APNG'], ['frame', 'Frame capture']] as [key, label]}
          <button
            type="button"
            class:active={mode === key}
            aria-pressed={mode === key}
            disabled={busy || opening}
            onclick={() => {
              mode = key as typeof mode;
            }}
          >
            {label}
          </button>
        {/each}
      </div>
      {#if mode === 'gif' && canUpload && canShare}
        <button
          type="button"
          class="button primary quick"
          disabled={!file || busy || opening}
          onclick={() => quickLink()}
        >
          <Icon name={savedLink && reusable ? 'copy' : 'link'} size={16} />
          {savedLink && reusable ? 'Copy GIF link' : 'Create unlisted GIF link'}
        </button>
        <p class="form-hint">Anyone with the link can view the GIF. Your video stays unchanged.</p>
      {/if}
      {#if savedLink}<label>
          Unlisted media link<input
            readonly
            value={savedLink}
            onclick={(e) => e.currentTarget.select()}
          />
        </label>{/if}
      {#if status}<p role="status">{status}</p>{/if}
      {#if error}<p role="alert" class="error">{error}</p>
        {#if retryEdge && mode === 'gif'}
          <button
            type="button"
            class="button small"
            disabled={busy || opening}
            onclick={() => {
              width = retryEdge;
              void convert();
            }}
          >
            Retry at {retryEdge}px
          </button>
        {/if}
      {/if}
      {#if busy && controller}<button
          class="button"
          type="button"
          onclick={() => controller?.abort()}
        >
          Cancel conversion
        </button>{/if}
      <h2>{mode === 'frame' ? 'Capture a moment' : 'Clip settings'}</h2>
      {#if sourceDuration > 30 && mode !== 'frame'}
        <p class="form-hint">
          Only the selected section will be exported. Choose up to 30 seconds.
        </p>
      {/if}
      {#if sourceWidth && width && fps}
        <p class="summary">
          {Math.max(1, Math.round(sourceWidth * scale))} × {Math.max(
            1,
            Math.round(sourceHeight * scale)
          )}
          {#if mode !== 'frame'}
            · {fps} FPS · {clipSeconds.toFixed(2)}s{/if}
        </p>
        {#if mode === 'gif' && sourceFps && sourceFps > 50}
          <p class="form-hint">
            GIF playback is limited to 50 FPS here. Share the original video for the full frame
            rate.
          </p>
        {:else if mode === 'gif' && !sourceFps && !reading}
          <p class="form-hint">Frame rate unavailable. Using 30 FPS by default.</p>
        {/if}
      {/if}
      <div class="preset-buttons" aria-label="Conversion presets">
        <button
          type="button"
          class="button small"
          disabled={!file || busy || opening}
          aria-pressed={width === sourceEdge && fps === sourceRate && colors === 256}
          onclick={() => preset('source')}
        >
          Source
        </button>
        <button
          type="button"
          class="button small"
          disabled={busy || opening}
          onclick={() => preset('fast')}
        >
          Fast
        </button>
        <button
          type="button"
          class="button small"
          disabled={busy || opening}
          onclick={() => preset('balanced')}
        >
          Balanced
        </button>
        <button
          type="button"
          class="button small"
          disabled={busy || opening}
          onclick={() => preset('detail')}
        >
          Detail
        </button>
      </div>
      <div class="pair">
        <label>
          Start (s)<input
            aria-label="Video clip start"
            type="number"
            min="0"
            max="600"
            step="any"
            bind:value={start}
            disabled={busy || opening}
            required
          />
        </label>
        <label>
          Length (s)<input
            aria-label="Video clip duration"
            type="number"
            min="0.1"
            max="30"
            step="any"
            bind:value={duration}
            disabled={busy || opening || mode === 'frame'}
            required
          />
        </label>
      </div>
      <div class="preset-buttons">
        <button
          type="button"
          class="button small"
          disabled={!file || busy || opening}
          onclick={usePlayhead}
        >
          Use playhead
        </button>
        <button
          type="button"
          class="button small"
          disabled={!file || busy || opening || start >= sourceDuration}
          onclick={previewClip}
        >
          Preview clip
        </button>
      </div>
      <div class="pair">
        <label>
          Max dimension<input
            aria-label="Video output size"
            type="number"
            min="1"
            max="4096"
            step="1"
            bind:value={width}
            disabled={busy || opening}
            required
          />
        </label><label>
          FPS<input
            aria-label="Video frame rate"
            type="number"
            min="1"
            max="50"
            step="any"
            bind:value={fps}
            disabled={busy || opening}
            required
          />
        </label>
      </div>
      <label>
        Palette<select use:customSelect={colors} bind:value={colors} disabled={busy || opening}>
          {#each [16, 32, 64, 128, 256] as n}<option value={n}>{n} colors</option>{/each}
        </select>
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={loop} disabled={busy || opening} />Loop animation
      </label>
      <button
        class="button"
        class:primary={mode !== 'gif' || !canUpload || !canShare}
        disabled={!file || busy || opening}
      >
        {mode === 'frame' ? 'Capture PNG frame' : `Convert to ${mode.toUpperCase()}`}
      </button>{#if mode !== 'frame'}<button
          class="button"
          type="button"
          disabled={!file || busy || opening}
          onclick={() => convert(true)}
        >
          Capture PNG frame
        </button>{/if}
      <p class="form-hint">
        {plannedFrames} planned frames{sourceDuration
          ? ` · ${sourceDuration.toFixed(1)}s source`
          : ''}. {mode === 'apng'
          ? 'APNG keeps more color detail but can be larger than GIF.'
          : 'Shorter clips return smaller files and quicker links.'}
      </p>
    </form>
  </div>
  {#if result}<section class="result">
      <img src={output} alt="Converted video output" />
      <div>
        <div class="eyebrow">READY TO KEEP</div>
        <h2>{result.format.toUpperCase()} · {bytes(result.blob.size)}</h2>
        <p>
          {result.width} × {result.height} · {result.frames} frames · {result.duration.toFixed(2)} seconds
          · converted in {elapsed.toFixed(2)}s
        </p>
        <div class="actions">
          <button
            class="button primary"
            onclick={() =>
              downloadBlob(
                result!.blob,
                `${file!.name.replace(/\.[^.]+$/, '')}-clip.${result!.format}`
              )}
          >
            Download {result.format.toUpperCase()}
          </button>{#if canUpload}<button
              class="button"
              disabled={busy || opening}
              onclick={() => save()}
            >
              Save to image library
            </button>{/if}{#if canUpload && canShare}<button
              class="button"
              disabled={busy || opening}
              onclick={() => save(true)}
            >
              {savedLink ? 'Copy link' : 'Save unlisted & copy link'}
            </button>{/if}{#if result.format === 'png'}<button
              class="button"
              onclick={() =>
                editFrame(new File([result!.blob], 'video-frame.png', { type: 'image/png' }))}
            >
              Edit captured frame
            </button>{/if}
        </div>
      </div>
      {#if canUpload && canShare}<p class="form-hint">
          Unlisted links can be opened by anyone who has the URL. Private saves still require
          sign-in.
        </p>{/if}
    </section>{/if}
  <p class="limits">
    MP4/M4V and WebM · 20 MiB input/output · up to 30 seconds · browser-supported codecs. Large
    clips may need lower FPS or dimensions. Only Save or Create unlisted GIF link uploads the
    result.
  </p>
</section>

<style>
  .preset-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .preset-buttons .small {
    padding: 7px 10px;
    font-size: 12px;
  }
  .preset-buttons [aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
  }
  .summary,
  [role='status'] {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }
  .quick {
    width: 100%;
  }
  .page-tabs {
    gap: 14px;
    flex-wrap: wrap;
    margin-bottom: 8px;
  }
  .video-studio {
    max-width: 1440px;
    margin: auto;
    padding: 16px 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
    margin-bottom: 18px;
  }
  h1 {
    font-size: clamp(24px, 2.4vw, 34px);
    letter-spacing: -0.04em;
    margin: 10px 0;
  }
  header p {
    margin: 0;
  }
  p,
  .limits {
    color: var(--muted);
    line-height: 1.6;
  }
  .button input[type='file'] {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .video-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 344px;
    gap: 24px;
  }
  .stage,
  .controls,
  .result {
    border: 1px solid var(--border);
    border-radius: 18px;
    overflow: hidden;
    background: var(--panel, var(--bg));
  }
  .stage {
    align-self: start;
    min-height: 400px;
    background: #100e17;
    color: #f4f0ff;
    display: flex;
    flex-direction: column;
    justify-content: center;
  }
  video {
    width: 100%;
    max-height: 560px;
  }
  .file-title {
    padding: 18px;
    display: flex;
    justify-content: space-between;
    gap: 12px;
    overflow-wrap: anywhere;
  }
  .file-title span {
    color: #aaa2b9;
    font-size: 12px;
  }
  .empty {
    text-align: center;
    padding: 50px 30px;
  }
  .empty > span {
    font-size: 68px;
    color: var(--accent);
  }
  .controls {
    padding: 18px;
    display: grid;
    gap: 12px;
    grid-template-columns: minmax(0, 1fr);
  }
  .controls h2,
  .controls p {
    margin: 0;
  }
  .controls label {
    min-width: 0;
    display: grid;
    gap: 7px;
    font-size: 12px;
  }
  .controls input,
  .controls select {
    min-width: 0;
    width: 100%;
    padding: 10px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .controls .check {
    display: flex;
    align-items: center;
  }
  .result > .form-hint {
    grid-column: 1 / -1;
    min-width: 0;
  }
  .check input {
    width: auto;
  }
  .result {
    display: grid;
    grid-template-columns: minmax(0, 300px) 1fr;
    gap: 24px;
    margin-top: 24px;
    padding: 24px;
    align-items: center;
  }
  .result img {
    max-width: 100%;
    max-height: 300px;
  }
  .actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .limits {
    font-size: 12px;
    margin-top: 24px;
  }
  .error {
    color: var(--danger, #e8919b);
  }
  @media (max-width: 800px) {
    header {
      align-items: flex-start;
      flex-direction: column;
    }
    .video-layout,
    .result {
      grid-template-columns: 1fr;
    }
    .stage {
      min-height: 220px;
    }
    .file-title {
      flex-direction: column;
    }
    .video-studio {
      padding: 20px 0;
    }
  }
</style>
