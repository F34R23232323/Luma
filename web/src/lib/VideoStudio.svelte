<script lang="ts">
  import { onDestroy } from 'svelte';
  import { customSelect } from './custom-select';
  import { convertVideo } from './video';
  import { settingsFor, type CompressionResult } from './compression';
  import { fileContent, type WorkspaceFile } from './files';
  import { bytes } from './types';
  import { downloadBlob, uploadStudio } from './studio';
  let {
    active = true,
    incoming = null,
    canUpload = false,
    refresh = async () => {},
    editFrame = () => {}
  }: {
    active?: boolean;
    incoming?: WorkspaceFile | null;
    canUpload?: boolean;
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
  $effect(() => {
    if (!active) player?.pause();
  });
  function clearResult() {
    if (output) URL.revokeObjectURL(output);
    output = '';
    result = null;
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
    try {
      const settings = {
        ...settingsFor('custom'),
        start,
        duration,
        fps,
        width,
        height: width,
        fit: 'inside' as const,
        format: still ? ('png' as const) : ('gif' as const),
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
      output = URL.createObjectURL(encoded.blob);
      status = still ? 'Frame ready to edit.' : 'GIF ready. The original video is unchanged.';
    } catch (e) {
      error = (e as Error).message;
      status = '';
    } finally {
      busy = false;
      controller = undefined;
    }
  }
  async function save() {
    if (!result || !file || busy) return;
    busy = true;
    error = '';
    try {
      await uploadStudio(
        result.blob,
        file.name.replace(/\.[^.]+$/, '') + '-clip',
        result.format,
        'private',
        (n) => (status = `Saving ${n}%`)
      );
      await refresh();
      status = 'Saved privately to the image library.';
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
        <video bind:this={player} controls preload="metadata" src={url}>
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
        void convert();
      }}
    >
      <h2>Clip settings</h2>
      <p>Times are in seconds. GIFs have no audio.</p>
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
        <input type="checkbox" bind:checked={loop} disabled={busy || opening} />Loop GIF
      </label>
      <button class="button primary" disabled={!file || busy || opening}>
        Convert to GIF
      </button><button
        class="button"
        type="button"
        disabled={!file || busy || opening}
        onclick={() => convert(true)}
      >
        Capture PNG frame
      </button>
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
          </button>{#if canUpload}<button class="button" disabled={busy || opening} onclick={save}>
              Save to image library
            </button>{/if}{#if result.format === 'png'}<button
              class="button"
              onclick={() =>
                editFrame(new File([result!.blob], 'video-frame.png', { type: 'image/png' }))}
            >
              Edit captured frame
            </button>{/if}
        </div>
      </div>
    </section>{/if}
  <p class="limits">
    MP4/M4V and WebM · 20 MiB input/output · up to 30 seconds · browser-supported codecs. Large
    clips may need lower FPS or dimensions. Conversion stays in your browser until you choose Save.
  </p>
</section>

<style>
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
