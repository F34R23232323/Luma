<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount, untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { api, direct, type Media } from './types';
  import { dimensions, paint, render, type Edit, type Point } from './editor';
  let {
    image,
    close,
    saved,
    toast
  }: {
    image: Media;
    close: () => void;
    saved: (version?: boolean) => void;
    toast: (v: string) => void;
  } = $props();
  let canvas: HTMLCanvasElement;
  let editorRoot: HTMLDivElement;
  let original: HTMLImageElement;
  let tool = $state('brush');
  let color = $state('#b7a1ff');
  let size = $state(6);
  let opacity = $state(1);
  let text = $state('');
  let edits = $state<Edit[]>([]);
  let history = $state<Edit[][]>([[]]);
  let cursor = $state(0);
  let busy = $state(false);
  let ready = $state(false);
  let error = $state('');
  let draft = $state<Edit | null>(null);
  let crop = $state<Edit | null>(null);
  let ratio = $state(0);
  let resizeWidth = $state(untrack(() => image.width));
  let resizeHeight = $state(untrack(() => image.height));
  let lock = $state(true);
  let before = $state(false);
  let layers = $state(true);
  let adjustments = $state(false);
  let brightness = $state(0);
  let contrast = $state(0);
  let saturation = $state(0);
  let outputFormat = $state('png');
  let outputQuality = $state(90);
  let outputBackground = $state('#ffffff');
  let progress = $state(0);
  let saveMode = $state('upload');
  let versionLabel = $state('');
  let snapshot: ImageData | null = null;
  let frame = 0;
  const tools = [
    ['brush', 'brush', 'Brush'],
    ['arrow', 'external', 'Arrow'],
    ['line', 'line', 'Line'],
    ['rectangle', 'square', 'Rectangle'],
    ['circle', 'circle', 'Circle'],
    ['text', 'text', 'Text'],
    ['highlight', 'highlighter', 'Highlight'],
    ['blur', 'blur', 'Blur region'],
    ['pixelate', 'grid', 'Pixelate region'],
    ['redact', 'shield', 'Permanent redaction'],
    ['crop', 'crop', 'Crop']
  ];
  onMount(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    editorRoot.focus();
    original = new Image();
    original.onload = () => {
      try {
        dimensions(original.naturalWidth, original.naturalHeight);
        render(canvas, original, []);
        resizeWidth = canvas.width;
        resizeHeight = canvas.height;
        ready = true;
      } catch (e) {
        error = (e as Error).message;
      }
    };
    original.onerror = () =>
      (error = 'The original image could not be loaded. Close the editor and try again.');
    original.src = direct(image);
    return () => {
      cancelAnimationFrame(frame);
      original.onload = null;
      original.onerror = null;
      snapshot = null;
      if (previousFocus?.isConnected) previousFocus.focus();
    };
  });
  function redraw() {
    render(canvas, original, before ? [] : edits);
    resizeWidth = canvas.width;
    resizeHeight = canvas.height;
  }
  function commit(next: Edit[]) {
    if (next.length > 100) {
      toast('A project can contain up to 100 layers. Export this image before continuing.');
      return;
    }
    edits = next;
    history = [...history.slice(0, cursor + 1), next].slice(-50);
    cursor = history.length - 1;
    crop = null;
    draft = null;
    snapshot = null;
    before = false;
    redraw();
  }
  function operation(kind: string, start: Point = { x: 0, y: 0 }): Edit {
    return {
      id: crypto.randomUUID(),
      kind,
      name: tools.find((t) => t[0] === kind)?.[2] || kind.replaceAll('-', ' '),
      visible: true,
      color,
      size,
      opacity,
      start,
      end: start
    };
  }
  function restore(index: number) {
    if (!history[index]) return;
    edits = history[index];
    cursor = index;
    crop = null;
    draft = null;
    snapshot = null;
    before = false;
    redraw();
  }
  function point(e: PointerEvent) {
    const r = canvas.getBoundingClientRect();
    return {
      x: Math.max(0, Math.min(canvas.width, ((e.clientX - r.left) * canvas.width) / r.width)),
      y: Math.max(0, Math.min(canvas.height, ((e.clientY - r.top) * canvas.height) / r.height))
    };
  }
  function down(e: PointerEvent) {
    if (!ready || busy || before || e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    crop = null;
    error = '';
    const start = point(e);
    draft = operation(tool, start);
    snapshot = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height);
    if (tool === 'text') {
      if (!text.trim()) {
        toast('Enter the text you want to place.');
        draft = null;
        snapshot = null;
        return;
      }
      draft.text = text;
      commit([...edits, structuredClone($state.snapshot(draft))]);
    } else if (tool === 'brush') draft.points = [start];
  }
  function drawDraft() {
    if (!draft || !snapshot) return;
    const ctx = canvas.getContext('2d')!;
    ctx.putImageData(snapshot, 0, 0);
    if (draft.kind === 'crop') {
      ctx.save();
      ctx.strokeStyle = '#ffffff';
      ctx.lineWidth = Math.max(2, canvas.width / 500);
      ctx.setLineDash([8, 6]);
      ctx.strokeRect(
        draft.start.x,
        draft.start.y,
        draft.end.x - draft.start.x,
        draft.end.y - draft.start.y
      );
      ctx.restore();
    } else paint(canvas, draft);
  }
  function move(e: PointerEvent) {
    if (!draft) return;
    let end = point(e);
    if (tool === 'crop' && ratio) {
      const dx = end.x - draft.start.x,
        dy = end.y - draft.start.y;
      let w = Math.abs(dx),
        h = w / ratio;
      const available = dy < 0 ? draft.start.y : canvas.height - draft.start.y;
      if (h > available) {
        h = available;
        w = h * ratio;
      }
      end = { x: draft.start.x + (dx < 0 ? -w : w), y: draft.start.y + (dy < 0 ? -h : h) };
    }
    draft.end = end;
    if (draft.kind === 'brush' && (draft.points?.length || 0) < 6000) draft.points?.push(end);
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(drawDraft);
  }
  function up(e: PointerEvent) {
    if (!draft) return;
    cancelAnimationFrame(frame);
    if (e.type === 'pointercancel') {
      draft = null;
      snapshot = null;
      redraw();
      return;
    }
    if (draft.kind === 'crop') {
      crop = structuredClone($state.snapshot(draft));
      draft = null;
      snapshot = null;
      redraw();
    } else commit([...edits, structuredClone($state.snapshot(draft))]);
  }
  function applyCrop() {
    if (!crop) return;
    if (Math.abs(crop.end.x - crop.start.x) < 1 || Math.abs(crop.end.y - crop.start.y) < 1) {
      toast('Select a larger crop.');
      return;
    }
    commit([
      ...edits,
      {
        ...crop,
        name: `Crop ${Math.round(Math.abs(crop.end.x - crop.start.x))} × ${Math.round(Math.abs(crop.end.y - crop.start.y))}`
      }
    ]);
  }
  function geometry(kind: string) {
    if (!ready || before) return;
    commit([...edits, operation(kind)]);
  }
  function resizeInput(which: 'width' | 'height', value: number) {
    if (!Number.isFinite(value)) return;
    if (which === 'width') {
      resizeWidth = value;
      if (lock) resizeHeight = Math.max(1, Math.round((value * canvas.height) / canvas.width));
    } else {
      resizeHeight = value;
      if (lock) resizeWidth = Math.max(1, Math.round((value * canvas.width) / canvas.height));
    }
  }
  function resize() {
    try {
      dimensions(resizeWidth, resizeHeight);
      commit([
        ...edits,
        {
          ...operation('resize'),
          name: `Resize ${resizeWidth} × ${resizeHeight}`,
          width: resizeWidth,
          height: resizeHeight
        }
      ]);
    } catch (e) {
      toast((e as Error).message);
    }
  }
  function adjust() {
    commit([
      ...edits,
      { ...operation('adjust'), name: 'Colour adjustments', brightness, contrast, saturation }
    ]);
    brightness = 0;
    contrast = 0;
    saturation = 0;
  }
  function watermark() {
    if (!text.trim()) {
      toast('Enter your watermark text first.');
      return;
    }
    commit([
      ...edits,
      { ...operation('watermark'), name: 'Text watermark', text, opacity: Math.min(0.5, opacity) }
    ]);
  }
  function reorder(index: number, direction: number) {
    const next = [...edits];
    const destination = index + direction;
    if (destination < 0 || destination >= next.length) return;
    [next[index], next[destination]] = [next[destination], next[index]];
    commit(next);
  }
  async function save() {
    busy = true;
    progress = 0;
    error = '';
    let session: string | undefined;
    try {
      const output = document.createElement('canvas');
      render(output, original, edits);
      if (outputFormat === 'jpg') {
        const ctx = output.getContext('2d')!;
        ctx.save();
        ctx.globalCompositeOperation = 'destination-over';
        ctx.fillStyle = outputBackground;
        ctx.fillRect(0, 0, output.width, output.height);
        ctx.restore();
      }
      const mime = outputFormat === 'jpg' ? 'image/jpeg' : 'image/' + outputFormat;
      const blob = await new Promise<Blob | null>((resolve) =>
        output.toBlob(resolve, mime, outputQuality / 100)
      );
      output.width = 0;
      output.height = 0;
      if (!blob || blob.type !== mime)
        throw new Error('This browser cannot encode the selected output format. Try PNG.');
      if (saveMode === 'version') {
        const form = new FormData();
        form.append('file', blob, `${image.title}-edited.${outputFormat}`);
        form.append('label', versionLabel);
        const response = await fetch(`/api/v1/images/${image.id}/versions`, {
          method: 'POST',
          body: form
        });
        const result = await response.json();
        if (!response.ok) throw new Error(result.error || 'The version could not be saved.');
        progress = 100;
        toast('Edited version saved');
        saved(true);
        return;
      }
      const result = await api<{ id: string }>('/uploads', 'POST', {
        filename: `${image.title}-edited.${outputFormat}`,
        size: blob.size,
        options: {
          folder: image.folder_id,
          visibility: image.visibility,
          format: outputFormat,
          quality: outputQuality,
          use_folder_defaults: false,
          retain_metadata: false
        }
      });
      session = result.id;
      for (let offset = 0; offset < blob.size; offset += 1048576) {
        const response = await fetch(`/api/v1/uploads/${session}`, {
          method: 'PATCH',
          headers: { 'Content-Type': 'application/octet-stream', 'Upload-Offset': String(offset) },
          body: blob.slice(offset, offset + 1048576)
        });
        if (!response.ok) throw new Error((await response.json()).error);
        progress = Math.min(95, Math.round(((offset + 1048576) / blob.size) * 95));
      }
      await api(`/uploads/${session}/complete`, 'POST');
      session = undefined;
      progress = 100;
      toast('Edited image saved as a new upload');
      saved();
    } catch (e) {
      error = (e as Error).message;
      toast(error);
      if (session) await api(`/uploads/${session}`, 'DELETE').catch(() => {});
    } finally {
      busy = false;
    }
  }
  function keys(e: KeyboardEvent) {
    if (e.key === 'Tab') {
      const items = Array.from(
        editorRoot.querySelectorAll<HTMLElement>(
          'button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex="0"]'
        )
      ).filter((e) => e.getClientRects().length);
      const first = items[0],
        last = items[items.length - 1];
      if (
        items.length &&
        ((e.shiftKey &&
          (document.activeElement === first || document.activeElement === editorRoot)) ||
          (!e.shiftKey &&
            (document.activeElement === last || document.activeElement === editorRoot)))
      ) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
      }
      return;
    }
    if (e.key === 'Escape' && !busy) {
      e.preventDefault();
      close();
      return;
    }
    if ((e.target as HTMLElement).matches('input,textarea,select') || !ready || busy) return;
    if ((e.ctrlKey || e.metaKey) && e.key === 'z') {
      e.preventDefault();
      restore(cursor + (e.shiftKey ? 1 : -1));
    }
    if ((e.ctrlKey || e.metaKey) && e.key === 'y') {
      e.preventDefault();
      restore(cursor + 1);
    }
  }
</script>

<svelte:window onkeydown={keys} />
<div
  class="editor-overlay"
  role="dialog"
  aria-modal="true"
  aria-label="Image editor"
  tabindex="-1"
  bind:this={editorRoot}
>
  <header class="viewer-header">
    <button class="button ghost" disabled={busy} onclick={close}>
      <Icon name="left" />Back to image
    </button>
    <div class="viewer-file">
      <Icon name="brush" />Edit image<span class="file-badge">{image.title}</span>
    </div>
    <div class="editor-save-controls">
      <select
        use:customSelect={saveMode}
        aria-label="Save destination"
        bind:value={saveMode}
        disabled={busy}
      >
        <option value="upload">New image</option><option value="version">Image version</option>
      </select>
      <button class="button primary" disabled={busy || !ready} onclick={save}>
        <Icon name={busy ? 'loader' : 'check'} class={busy ? 'spin' : ''} />{busy
          ? `Saving ${progress}%`
          : saveMode === 'version'
            ? 'Save version'
            : 'Save a new image'}
      </button>
    </div>
  </header>
  <div class="editor-toolbar">
    <div class="editor-tools">
      {#each tools as [value, icon, label]}<button
          class="icon-button"
          class:active={tool === value}
          aria-label={label}
          title={label}
          disabled={!ready || busy || before}
          onclick={() => {
            tool = value;
            crop = null;
          }}
        >
          <Icon name={icon} />
        </button>{/each}
    </div>
    <span class="divider"></span><label class="color-picker" aria-label="Drawing color">
      <input type="color" bind:value={color} />
    </label><label class="brush-size">
      Size<input type="range" min="2" max="60" bind:value={size} />
    </label><label class="brush-opacity">
      Opacity<input type="range" min="0.1" max="1" step="0.05" bind:value={opacity} />
    </label><button
      class="icon-button"
      aria-label="Undo"
      disabled={!ready || busy || cursor === 0}
      onclick={() => restore(cursor - 1)}
    >
      <Icon name="undo" />
    </button><button
      class="icon-button"
      aria-label="Redo"
      disabled={!ready || busy || cursor >= history.length - 1}
      onclick={() => restore(cursor + 1)}
    >
      <Icon name="redo" />
    </button><button
      class="button small"
      disabled={!ready || busy}
      aria-pressed={before}
      onclick={() => {
        before = !before;
        redraw();
      }}
    >
      <Icon name="compare" size={14} />{before ? 'Show edits' : 'Before & after'}
    </button><button class="button small" aria-pressed={layers} onclick={() => (layers = !layers)}>
      <Icon name="collections" size={14} />Layers
    </button>
  </div>
  <div class="editor-options">
    {#if tool === 'brush'}<div class="brush-presets">
        <span>
          Brush
        </span>{#each [['Fine', 3, 1], ['Marker', 18, 0.6], ['Soft', 36, 0.2]] as [label, width, alpha]}<button
            class="text-button"
            onclick={() => {
              size = Number(width);
              opacity = Number(alpha);
            }}
          >
            {label}
          </button>{/each}
      </div>{/if}
    {#if tool === 'text'}<input
        class="editor-text"
        aria-label="Text overlay"
        bind:value={text}
        placeholder="Enter text, then click your image…"
      />{/if}
    {#if tool === 'crop'}<label>
        Crop ratio<select
          use:customSelect={ratio}
          aria-label="Crop aspect ratio"
          bind:value={ratio}
        >
          <option value={0}>Free crop</option><option value={1}>1:1</option><option value={4 / 3}>
            4:3
          </option><option value={3 / 2}>3:2</option><option value={16 / 9}>16:9</option><option
            value={9 / 16}
          >
            9:16
          </option>
        </select>
      </label>{#if crop}<button class="button small" onclick={applyCrop}>
          Apply crop {Math.round(Math.abs(crop.end.x - crop.start.x))} × {Math.round(
            Math.abs(crop.end.y - crop.start.y)
          )}
        </button>{/if}{/if}
    <span class="flex-spacer"></span><button
      class="icon-button"
      aria-label="Rotate image"
      disabled={!ready || busy || before}
      onclick={() => geometry('rotate')}
    >
      <Icon name="rotate" />
    </button><button
      class="icon-button"
      aria-label="Flip horizontally"
      disabled={!ready || busy || before}
      onclick={() => geometry('flip-horizontal')}
    >
      <Icon name="flip" />
    </button><button
      class="icon-button"
      aria-label="Flip vertically"
      disabled={!ready || busy || before}
      onclick={() => geometry('flip-vertical')}
    >
      <Icon name="flip" class="vertical-flip" />
    </button><button
      class="button small"
      aria-expanded={adjustments}
      onclick={() => (adjustments = !adjustments)}
    >
      <Icon name="sliders" size={14} />Size & colour
    </button>
  </div>
  {#if adjustments}<div class="editor-adjustments">
      <fieldset>
        <legend>Resize</legend>
        <div class="resize-edit">
          <label>
            Width<input
              type="number"
              min="1"
              max="8192"
              value={resizeWidth}
              oninput={(e) => resizeInput('width', e.currentTarget.valueAsNumber)}
            />
          </label><button
            class="icon-button"
            aria-label="Lock resize aspect ratio"
            aria-pressed={lock}
            onclick={() => (lock = !lock)}
          >
            <Icon name={lock ? 'link' : 'unlink'} />
          </button><label>
            Height<input
              type="number"
              min="1"
              max="8192"
              value={resizeHeight}
              oninput={(e) => resizeInput('height', e.currentTarget.valueAsNumber)}
            />
          </label><button class="button small" disabled={!ready || busy || before} onclick={resize}>
            Resize
          </button>
        </div>
      </fieldset>
      <fieldset>
        <legend>Colour</legend>
        <div class="colour-edit">
          <label>
            Brightness<input type="range" min="-100" max="100" bind:value={brightness} />
          </label><label>
            Contrast<input type="range" min="-100" max="100" bind:value={contrast} />
          </label><label>
            Saturation<input type="range" min="-100" max="200" bind:value={saturation} />
          </label><button
            class="button small"
            disabled={!ready || busy || before || (!brightness && !contrast && !saturation)}
            onclick={adjust}
          >
            Apply colour
          </button>
        </div>
      </fieldset>
      <fieldset>
        <legend>Watermark</legend>
        <div class="watermark-edit">
          <input
            aria-label="Watermark text"
            maxlength="200"
            placeholder="Your name or signature"
            bind:value={text}
          /><button class="button small" disabled={!ready || busy || before} onclick={watermark}>
            Add watermark
          </button>
        </div>
      </fieldset>
    </div>{/if}
  {#if saveMode === 'version'}<div class="version-details">
      <input
        aria-label="Version label"
        maxlength="80"
        placeholder="Version label (optional)"
        bind:value={versionLabel}
      /><span>Versions use the original image’s visibility and share links.</span>
    </div>{/if}
  {#if error}<p class="editor-error" role="alert">{error}</p>{/if}
  <div class="editor-workspace" class:with-layers={layers}>
    <div class="editor-canvas">
      <canvas
        bind:this={canvas}
        onpointerdown={down}
        onpointermove={move}
        onpointerup={up}
        onpointercancel={up}
        aria-label="Image editing canvas"
      ></canvas>{#if before}<span class="before-label">Original</span>{/if}
    </div>
    {#if layers}<aside class="editor-layers" aria-label="Editing layers">
        <h3>Layers & history <span>{edits.length}</span></h3>
        <p>Layers apply from top to bottom. Export flattens visible layers into pixels.</p>
        <div class="original-layer"><Icon name="lock" size={14} />Original image</div>
        {#each edits as edit, index}<div class="edit-layer">
            <label>
              <input
                type="checkbox"
                checked={edit.visible}
                disabled={busy}
                aria-label={`Show ${edit.name} layer ${index + 1}`}
                onchange={() =>
                  commit(edits.map((e, i) => (i === index ? { ...e, visible: !e.visible } : e)))}
              /><span>{index + 1}. {edit.name}</span>
            </label>
            <div>
              <button
                class="icon-button"
                aria-label={`Move layer ${index + 1} earlier`}
                disabled={busy || index === 0}
                onclick={() => reorder(index, -1)}
              >
                <Icon name="left" size={13} />
              </button><button
                class="icon-button"
                aria-label={`Move layer ${index + 1} later`}
                disabled={busy || index === edits.length - 1}
                onclick={() => reorder(index, 1)}
              >
                <Icon name="right" size={13} />
              </button><button
                class="icon-button"
                aria-label={`Delete layer ${index + 1}`}
                disabled={busy}
                onclick={() => commit(edits.filter((_, i) => i !== index))}
              >
                <Icon name="trash" size={13} />
              </button>
            </div>
          </div>{/each}{#if !edits.length}<p>
            Draw, crop or adjust your image to add the first layer.
          </p>{/if}<small>{cursor + 1} of {history.length} history states</small>
      </aside>{/if}
  </div>
  <footer class="editor-footer">
    <div>
      <Icon name="info" size={15} />{tool === 'redact'
        ? 'Opaque black redactions are flattened into exported pixels. The original remains in your library.'
        : tool === 'blur' || tool === 'pixelate'
          ? 'Blur and pixelation are visual effects. Use Permanent redaction to conceal sensitive content.'
          : tool === 'crop'
            ? 'Drag to select your crop, then choose Apply crop.'
            : 'Draw on the image. Toggle, reorder or remove layers before exporting.'}
    </div>
    <div class="editor-export">
      <label>
        Format<select
          use:customSelect={outputFormat}
          aria-label="Editor output format"
          bind:value={outputFormat}
        >
          <option value="png">PNG</option><option value="jpg">JPG</option><option value="webp">
            WebP
          </option>
        </select>
      </label>{#if outputFormat !== 'png'}<label>
          Quality<input type="number" min="1" max="100" bind:value={outputQuality} />
        </label>{/if}{#if outputFormat === 'jpg'}<input
          type="color"
          aria-label="JPEG background"
          bind:value={outputBackground}
        />{/if}<span>{resizeWidth} × {resizeHeight}</span>
    </div>
  </footer>
</div>

<style>
  .editor-save-controls {
    display: flex;
    gap: 8px;
    align-items: center;
    min-width: 0;
  }
  .editor-save-controls :is(select, :global(.custom-select-trigger)) {
    width: 130px;
    font-size: 12px;
  }
  .version-details {
    padding: 8px 24px;
    display: flex;
    gap: 16px;
    align-items: center;
    font-size: 11px;
    color: var(--muted);
    flex-wrap: wrap;
  }
  .version-details input {
    width: 220px;
    font-size: 12px;
  }
  @media (max-width: 600px) {
    .editor-save-controls :is(select, :global(.custom-select-trigger)) {
      width: 105px;
      padding: 8px;
      font-size: 10px;
    }
    .editor-save-controls .button {
      font-size: 10px;
      padding: 8px;
    }
    .editor-save-controls {
      gap: 4px;
    }
  }
  .editor-toolbar {
    flex-wrap: wrap;
    gap: 10px;
  }
  .editor-tools {
    flex-wrap: wrap;
  }
  .brush-opacity {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--muted);
  }
  .brush-opacity input {
    width: 65px;
  }
  .editor-options {
    display: flex;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
    padding: 10px 24px;
    border-bottom: 1px solid var(--line);
    background: var(--surface);
  }
  .editor-options > label {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 11px;
  }
  .editor-options :is(select, :global(.custom-select-trigger)) {
    width: 110px;
    padding: 7px 28px 7px 9px;
  }
  .brush-presets {
    display: flex;
    gap: 12px;
    align-items: center;
    font-size: 11px;
    color: var(--muted);
  }
  .editor-adjustments {
    display: flex;
    gap: 12px;
    padding: 12px 24px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
  }
  .editor-adjustments fieldset {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 10px;
    min-width: 0;
    flex: 1;
  }
  .editor-adjustments legend {
    color: var(--muted);
    font-size: 11px;
    padding: 0 6px;
  }
  .resize-edit,
  .colour-edit,
  .watermark-edit {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .editor-adjustments label {
    font-size: 10px;
    flex: 1;
    min-width: 0;
  }
  .editor-adjustments input[type='number'] {
    width: 80px;
    padding: 7px;
  }
  .editor-adjustments input {
    min-width: 0;
  }
  .editor-adjustments .button {
    white-space: nowrap;
  }
  .editor-workspace {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .editor-workspace.with-layers {
    grid-template-columns: minmax(0, 1fr) 230px;
  }
  .editor-canvas {
    min-height: 0;
    position: relative;
    overflow: auto;
  }
  .editor-canvas canvas {
    max-height: 100%;
    max-width: 100%;
    width: auto;
    height: auto;
  }
  .editor-layers {
    background: var(--surface);
    border-left: 1px solid var(--line);
    padding: 18px 14px;
    overflow: auto;
  }
  .editor-layers h3 {
    font-size: 13px;
    display: flex;
    gap: 8px;
  }
  .editor-layers h3 span {
    color: var(--faint);
  }
  .editor-layers p {
    font-size: 11px;
    line-height: 1.65;
    color: var(--muted);
  }
  .editor-layers small {
    font-size: 10px;
    color: var(--faint);
    display: block;
    margin-top: 18px;
  }
  .original-layer {
    display: flex;
    gap: 8px;
    padding: 12px 0;
    color: var(--faint);
    font-size: 11px;
  }
  .edit-layer {
    border-top: 1px solid var(--line);
    padding: 10px 0;
  }
  .edit-layer label {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 11px;
    text-transform: capitalize;
  }
  .edit-layer label span {
    overflow-wrap: anywhere;
  }
  .edit-layer > div {
    display: flex;
    justify-content: flex-end;
  }
  .edit-layer .icon-button {
    width: 24px;
    height: 24px;
  }
  .before-label {
    position: absolute;
    left: 20px;
    top: 20px;
    background: #111b;
    border: 1px solid var(--line);
    padding: 6px 10px;
    border-radius: 6px;
    font-size: 12px;
  }
  .editor-footer {
    gap: 18px;
    flex-wrap: wrap;
  }
  .editor-footer > div:first-child {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 200px;
    line-height: 1.6;
  }
  .editor-export {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .editor-export label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
  }
  .editor-export :is(select, :global(.custom-select-trigger)) {
    width: 85px;
    padding: 6px 25px 6px 8px;
    font-size: 11px;
  }
  .editor-export input[type='number'] {
    width: 64px;
    padding: 6px;
    font-size: 11px;
  }
  .editor-export input[type='color'] {
    width: 30px;
    height: 28px;
    padding: 2px;
  }
  .editor-error {
    margin: 0;
    padding: 12px 24px;
    background: #80333333;
    color: #f4adad;
    font-size: 13px;
  }
  :global(.vertical-flip) {
    transform: rotate(90deg);
  }
  @media (max-width: 800px) {
    .editor-workspace.with-layers {
      grid-template-columns: minmax(0, 1fr) 170px;
    }
    .editor-options,
    .editor-adjustments {
      padding: 10px 14px;
    }
    .editor-layers {
      padding: 10px;
    }
    .editor-toolbar {
      padding: 10px 14px;
    }
    .editor-export {
      flex-wrap: wrap;
    }
    .editor-adjustments fieldset {
      flex-basis: 100%;
    }
    .editor-footer {
      padding: 10px 14px;
      font-size: 10px;
    }
    .editor-footer > div:first-child {
      min-width: 100%;
    }
  }
  @media (max-width: 500px) {
    .editor-workspace.with-layers {
      grid-template-columns: 1fr;
      grid-template-rows: minmax(160px, 1fr) 140px;
    }
    .editor-layers {
      border-top: 1px solid var(--line);
      border-left: 0;
    }
    .editor-layers h3 {
      margin: 0 0 8px;
    }
    .editor-layers p {
      display: none;
    }
    .editor-toolbar .button {
      font-size: 10px;
    }
    .editor-canvas {
      padding: 12px;
    }
    .editor-adjustments {
      max-height: 220px;
      overflow: auto;
    }
    .editor-tools .icon-button {
      width: 30px;
      height: 30px;
    }
    .brush-presets {
      gap: 8px;
    }
    .editor-options {
      gap: 8px;
    }
    .editor-footer > div:first-child {
      font-size: 10px;
    }
  }
</style>
