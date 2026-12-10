<script lang="ts">
  import { onDestroy } from 'svelte';
  import { customSelect } from './custom-select';
  import { convertVideo } from './video';
  import { settingsFor, type CompressionResult } from './compression';
  import { fileContent, type WorkspaceFile } from './files';
  import { bytes, copy } from './types';
  import { downloadBlob, uploadStudio } from './studio';
  let {
    active = true,
    incoming = null,
    canUpload = false,
    canShare = false,
    refresh = async () => {},
    editFrame = () => {}
  }: {
    active?: boolean;
    incoming?: WorkspaceFile | null;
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
    fps = $state(10),
    width = $state(480),
    colors = $state(128),
    loop = $state(true);
  let controller = $state.raw<AbortController>();
  let opening = $state(false);
  let player = $state<HTMLVideoElement>();
  let mode = $state<'gif' | 'apng' | 'frame'>('gif');
  let elapsed = $state(0);
  let sourceDuration = $state(0);
  let previewing = $state(false);
  let savedLink = $state('');
  const plannedFrames = $derived(mode === 'frame' ? 1 : Math.ceil(Math.min(duration || 0, sourceDuration ? Math.max(0, sourceDuration - start) : duration || 0) * (fps || 0)));
  function preset(name: 'fast' | 'balanced' | 'detail') {
    [width, fps, colors] = name === 'fast' ? [320, 8, 64] : name === 'balanced' ? [480, 10, 128] : [640, 15, 256];
  }
  function usePlayhead() { if (player) start = Math.min(600, Math.round(player.currentTime * 10) / 10); }
  async function previewClip() {
    if (!player) return;
    if (!Number.isFinite(start) || !Number.isFinite(duration) || start < 0 || start >= sourceDuration || duration <= 0) { error = 'Choose a valid start time and clip length before previewing.'; return; }
    player.currentTime = start;
    previewing = true;
    try { await player.play(); } catch { previewing = false; }
  }
  $effect(() => {
    if (!active) player?.pause();
  });
  function clearResult() {
    if (output) URL.revokeObjectURL(output);
    output = '';
    result = null;
    savedLink = '';
    elapsed = 0;
  }
  function choose(next: File) {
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
    opening = true;
    error = '';
    status = `Opening ${selected.filename}…`;
    void fetch(fileContent(selected.id), { cache: 'no-store', signal: cancel.signal })
      .then(async (r) => {
        if (!r.ok) throw new Error('Could not load the private video.');
        const blob = await r.blob();
        if (!cancel.signal.aborted)
          choose(new File([blob], selected.filename, { type: selected.mime }));
      })
      .catch((e) => {
        if (!cancel.signal.aborted) error = e.message;
      })
      .finally(() => {
        if (!cancel.signal.aborted) opening = false;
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
    const began = performance.now();
    try {
      const settings = {
        ...settingsFor('custom'),
        start,
        duration,
        fps,
        width,
        height: width,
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
      elapsed = (performance.now() - began) / 1000;
      output = URL.createObjectURL(encoded.blob);
      status = still ? 'Frame ready to edit.' : `${encoded.format.toUpperCase()} ready. The original video is unchanged.`;
    } catch (e) {
      error = (e as Error).message;
      status = '';
    } finally {
      busy = false;
      controller = undefined;
    }
  }
  async function save(share = false) {
    if (!result || !file || busy) return;
    if (share && !canShare) return;
    if (share && savedLink) { await copy(savedLink).catch(() => { error = 'Could not copy. Select the link below instead.'; }); return; }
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
      status = share ? 'Saved unlisted. Anyone with the link can view it.' : 'Saved privately to the image library.';
      if (share) {
        savedLink = new URL(saved.url, location.origin).href;
        await copy(savedLink).catch(() => { error = 'Saved successfully. Select the link below to copy it manually.'; });
      }
      void refresh().catch(() => {});
    } catch (e) {
      error = (e as Error).message;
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
      <div class="eyebrow">MOTION TO MOMENT</div>
      <h1>Make a clip. Keep a moment<span>.</span></h1>
      <p>Trim a video into a GIF, or capture a frame for the image editor.</p>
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
  {#if error}<p role="alert" class="error">{error}</p>{/if}
  <div class="video-layout">
    <div class="stage">
      {#if file}<div class="file-title">{file.name} <span>{bytes(file.size)} · Original</span></div>
        <video bind:this={player} controls preload="metadata" src={url}
          onloadedmetadata={() => { sourceDuration = Number.isFinite(player?.duration) ? player!.duration : 0; }}
          ontimeupdate={() => { if (previewing && player && player.currentTime >= start + duration) { player.pause(); previewing = false; } }}>
          <track kind="captions" />
        </video>{:else}<div class="empty">
          <span>▷</span>
          <h2>Your footage, a little lighter.</h2>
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
          <button type="button" class:active={mode === key} aria-pressed={mode === key} disabled={busy || opening} onclick={() => { mode = key as typeof mode; }}>{label}</button>
        {/each}
      </div>
      <h2>{mode === 'frame' ? 'Capture a moment' : 'Clip settings'}</h2>
      <p>Times are in seconds. GIFs have no audio.</p>
      <div class="preset-buttons" aria-label="Conversion presets">
        <button type="button" class="button small" disabled={busy || opening} onclick={() => preset('fast')}>Fast</button>
        <button type="button" class="button small" disabled={busy || opening} onclick={() => preset('balanced')}>Balanced</button>
        <button type="button" class="button small" disabled={busy || opening} onclick={() => preset('detail')}>Detail</button>
      </div>
      <p class="form-hint">Fast uses 320px / 8 FPS / 64 colors. Fewer pixels and frames mean less conversion work.</p>
      <div class="preset-buttons">
        <button type="button" class="button small" disabled={!file || busy || opening} onclick={usePlayhead}>Use playhead</button>
        <button type="button" class="button small" disabled={!file || busy || opening || start >= sourceDuration} onclick={previewClip}>Preview clip</button>
      </div>
      <label>
        Start time<input
          aria-label="Video clip start"
          type="number"
          min="0"
          max="600"
          step="0.1"
          bind:value={start}
          disabled={busy || opening}
          required
        />
      </label>
      <label>
        Clip length<input
          aria-label="Video clip duration"
          type="number"
          min="0.1"
          max="30"
          step="0.1"
          bind:value={duration}
          disabled={busy || opening}
          required
        />
      </label>
      <div class="pair">
        <label>
          Max dimension<input
            aria-label="Video output size"
            type="number"
            min="16"
            max="2048"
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
            max="30"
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
      <button class="button primary" disabled={!file || busy || opening}>
        {mode === 'frame' ? 'Capture PNG frame' : `Convert to ${mode.toUpperCase()}`}
      </button>{#if mode !== 'frame'}<button
        class="button"
        type="button"
        disabled={!file || busy || opening}
        onclick={() => convert(true)}
      >
        Capture PNG frame
      </button>{/if}
      <p class="form-hint">{plannedFrames} planned frames{sourceDuration ? ` · ${sourceDuration.toFixed(1)}s source` : ''}. {mode === 'apng' ? 'APNG keeps more color detail but can be larger than GIF.' : 'Shorter clips return smaller files and quicker links.'}</p>
      {#if busy && controller}<button
          class="button"
          type="button"
          onclick={() => controller?.abort()}
        >
          Cancel conversion
        </button>{/if}
    </form>
  </div>
  {#if status}<p role="status">{status}</p>{/if}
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
          </button>{#if canUpload}<button class="button" disabled={busy || opening} onclick={() => save()}>
              Save to image library
            </button>{/if}{#if canUpload && canShare}<button class="button" disabled={busy || opening} onclick={() => save(true)}>{savedLink ? 'Copy link' : 'Save unlisted & copy link'}</button>{/if}{#if result.format === 'png'}<button
              class="button"
              onclick={() =>
                editFrame(new File([result!.blob], 'video-frame.png', { type: 'image/png' }))}
            >
              Edit captured frame
            </button>{/if}
        </div>
      </div>
      {#if canUpload && canShare}<p class="form-hint">Unlisted links can be opened by anyone who has the URL. Private saves still require sign-in.</p>{/if}
      {#if savedLink}<label>Unlisted media link<input readonly value={savedLink} onclick={(e) => e.currentTarget.select()} /></label>{/if}
    </section>{/if}
  <p class="limits">
    MP4/M4V and WebM · 20 MiB input/output · up to 30 seconds · browser-supported codecs. Large
    clips may need lower FPS or dimensions. Conversion stays in your browser until you choose Save.
  </p>
</section>

<style>
  .preset-buttons { display: flex; flex-wrap: wrap; gap: 8px; }
  .page-tabs { gap: 14px; flex-wrap: wrap; margin-bottom: 8px; }
  .video-studio {
    max-width: 1440px;
    margin: auto;
    padding: 32px 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
    margin-bottom: 30px;
  }
  h1 {
    font-size: clamp(26px, 3vw, 42px);
    letter-spacing: -0.04em;
    margin: 10px 0;
  }
  h1 span {
    color: var(--accent);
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
    grid-template-columns: minmax(0, 1fr) 300px;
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
    padding: 24px;
    display: grid;
    gap: 14px;
  }
  .controls h2,
  .controls p {
    margin: 0;
  }
  .controls label {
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
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .controls .check {
    display: flex;
    align-items: center;
  }
  .result > .form-hint, .result > label { grid-column: 1 / -1; min-width: 0; }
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
