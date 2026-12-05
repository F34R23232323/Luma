<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { pastedImages, readClipboardImages } from './clipboard';
  import { api, direct, thumb, copy, type Media } from './types';
  import {
    drawStudio,
    decode,
    canvasBlob,
    downloadBlob,
    projectStore,
    exportProject,
    importProject,
    uploadStudio,
    type Region,
    type Project
  } from './studio';

  let {
    owner,
    active,
    canUpload,
    canShare,
    maxUploadMB,
    toast,
    refresh,
    incoming = null
  }: {
    owner: string;
    active: boolean;
    canUpload: boolean;
    canShare: boolean;
    maxUploadMB: number;
    toast: (message: string) => void;
    refresh: () => Promise<void>;
    incoming?: File | null;
  } = $props();
  let canvas = $state<HTMLCanvasElement>(null!);
  let image = $state.raw<HTMLImageElement | null>(null);
  let source: Blob | null = null;
  let id: string = crypto.randomUUID();
  let name = $state('Untitled image');
  let regions = $state<Region[]>([]);
  let selected = $state('');
  let history = $state<Region[][]>([[]]);
  let cursor = $state(0);
  let kind = $state<Region['kind']>('blur');
  let shape = $state<Region['shape']>('rectangle');
  let size = $state(160);
  let intensity = $state(100);
  let color = $state('#000000');
  let mode = $state<'draw' | 'select'>('draw');
  let compare = $state(false);
  let zoom = $state(0);
  let format = $state('png');
  let quality = $state(90);
  let background = $state('#ffffff');
  let projects = $state<Project[]>([]);
  let dirty = $state(false);
  let savedAt = $state(0);
  let busy = $state(false);
  let clipboardBusy = $state(false);
  let error = $state('');
  let link = $state('');
  let linkPublic = $state(false);
  let progress = $state(0);
  let library = $state<Media[]>([]);
  let libraryOpen = $state(false);
  let query = $state('');
  let libraryPage = $state(0);
  let libraryTotal = $state(0);
  let draft = $state<Region | null>(null);
  let start: { x: number; y: number } | null = null;
  let pointerId: number | null = null;
  let moving: Region | null = null;
  let input: HTMLInputElement;
  let projectInput: HTMLInputElement;
  const selectedRegion = $derived(regions.find((r) => r.id === selected));
  const labels = {
    blur: 'Soft blur',
    pixelate: 'Pixelate',
    motion: 'Motion blur',
    solid: 'Solid cover'
  };
  const displayRegions = $derived(
    draft
      ? regions.some((r) => r.id === draft?.id)
        ? regions.map((r) => (r.id === draft?.id ? draft : r))
        : [...regions, draft]
      : regions
  );

  $effect(() => {
    if (canvas && image) drawStudio(canvas, image, compare ? [] : displayRegions);
  });
  onMount(() => {
    void loadProjects();
  });
  async function loadProjects() {
    try {
      projects = await projectStore(owner, 'list');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  function changed() {
    dirty = true;
    link = '';
    savedAt = 0;
  }
  function commit(next: Region[]) {
    if (next.length > 100) {
      error = 'A project supports up to 100 regions.';
      draft = null;
      return;
    }
    regions = next;
    history = [...history.slice(0, cursor + 1), structuredClone($state.snapshot(next))].slice(-50);
    cursor = history.length - 1;
    draft = null;
    compare = false;
    changed();
  }
  function undo(step: number) {
    if (!history[cursor + step]) return;
    cursor += step;
    regions = structuredClone($state.snapshot(history[cursor]));
    selected = '';
    draft = null;
    compare = false;
    changed();
  }
  function snapshot(): Project {
    if (!source) throw new Error('Open an image first.');
    return {
      version: 1,
      id,
      name: name.trim() || 'Untitled image',
      source,
      regions: structuredClone($state.snapshot(regions)),
      updated: Date.now()
    };
  }
  async function saveProject() {
    busy = true;
    error = '';
    try {
      const p = snapshot();
      await projectStore(owner, 'save', p);
      dirty = false;
      savedAt = p.updated;
      await loadProjects();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function backup() {
    busy = true;
    error = '';
    try {
      await exportProject(snapshot());
      toast('Project backup downloaded, including the original image.');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  function replaceAllowed() {
    return !dirty || confirm('Replace the current image? Unsaved project changes will be lost.');
  }
  async function open(sourceFile: Blob, title: string, project?: Project) {
    if (busy || !replaceAllowed()) return false;
    busy = true;
    error = '';
    try {
      const decoded = await decode(sourceFile);
      const normalized = document.createElement('canvas');
      drawStudio(normalized, decoded, []);
      const blob = await canvasBlob(normalized);
      if (blob.size > 20 * 1024 * 1024)
        throw new Error(
          'The decoded image is too large to save as a project. Choose a smaller image.'
        );
      image = decoded;
      source = blob;
      id = project?.id || crypto.randomUUID();
      name = title.slice(0, 200);
      regions = project?.regions || [];
      history = [structuredClone($state.snapshot(regions))];
      cursor = 0;
      selected = '';
      draft = null;
      start = null;
      pointerId = null;
      moving = null;
      dirty = !project;
      savedAt = project?.updated || 0;
      link = '';
      compare = false;
      zoom = 0;
      libraryOpen = false;
      return true;
    } catch (e) {
      error = `Could not open image: ${(e as Error).message} Use a browser-supported image, or upload it to the library for conversion first.`;
      return false;
    } finally {
      busy = false;
    }
  }
  async function openFile(file?: File) {
    if (file) await open(file, file.name.replace(/\.[^.]+$/, ''));
  }
  $effect(() => { const file = incoming; if (file) untrack(() => void openFile(file)); });
  async function restoreFile(file?: File) {
    if (!file || busy) return;
    try {
      const p = await importProject(file);
      if (await open(p.source, p.name, p)) {
        dirty = true;
        savedAt = 0;
      }
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function removeProject(p: Project) {
    if (!confirm(`Delete saved project “${p.name}” from this browser?`)) return;
    busy = true;
    try {
      await projectStore(owner, 'delete', p.id);
      if (id === p.id) changed();
      await loadProjects();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function browse(reset = false) {
    if (reset) libraryPage = 0;
    libraryOpen = true;
    busy = true;
    error = '';
    try {
      const result = await api<{ images: Media[]; total: number }>(
        `/images?limit=24&page=${libraryPage}&q=${encodeURIComponent(query)}`
      );
      library = result.images;
      libraryTotal = result.total;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function openLibrary(m: Media) {
    busy = true;
    error = '';
    try {
      const response = await fetch(direct(m));
      if (!response.ok) throw new Error('This image could not be loaded.');
      const blob = await response.blob();
      busy = false;
      await open(blob, m.title);
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  function point(e: PointerEvent) {
    const rect = canvas.getBoundingClientRect();
    return {
      x: Math.round(
        Math.max(0, Math.min(canvas.width, ((e.clientX - rect.left) * canvas.width) / rect.width))
      ),
      y: Math.round(
        Math.max(0, Math.min(canvas.height, ((e.clientY - rect.top) * canvas.height) / rect.height))
      )
    };
  }
  function select(r: Region) {
    selected = r.id;
    kind = r.kind;
    shape = r.shape;
    size = r.size;
    intensity = r.intensity;
    color = r.color;
  }
  function down(e: PointerEvent) {
    if (!image || busy || compare || e.button !== 0 || pointerId !== null) return;
    start = point(e);
    pointerId = e.pointerId;
    canvas.setPointerCapture(e.pointerId);
    if (mode === 'select') {
      const found = [...regions]
        .reverse()
        .find(
          (r) =>
            start!.x >= r.x &&
            start!.x <= r.x + r.width &&
            start!.y >= r.y &&
            start!.y <= r.y + r.height
        );
      if (found) {
        select(found);
        moving = { ...found };
        draft = { ...found };
      } else {
        selected = '';
        moving = null;
      }
    } else {
      moving = null;
      selected = '';
      draft = {
        id: crypto.randomUUID(),
        kind,
        shape,
        x: start.x,
        y: start.y,
        width: 0,
        height: 0,
        size,
        intensity,
        intensityMode: 'blend',
        color
      };
    }
  }
  function move(e: PointerEvent) {
    if (e.pointerId !== pointerId || !start || !draft) return;
    const p = point(e);
    if (moving)
      draft = {
        ...draft,
        x: Math.max(0, Math.min(canvas.width - moving.width, moving.x + p.x - start.x)),
        y: Math.max(0, Math.min(canvas.height - moving.height, moving.y + p.y - start.y))
      };
    else
      draft = {
        ...draft,
        x: Math.min(start.x, p.x),
        y: Math.min(start.y, p.y),
        width: Math.abs(start.x - p.x),
        height: Math.abs(start.y - p.y)
      };
  }
  function up(e: PointerEvent) {
    if (e.pointerId !== pointerId) return;
    if (e.type !== 'pointercancel') move(e);
    if (draft && draft.width >= 1 && draft.height >= 1 && e.type !== 'pointercancel') {
      const r = { ...draft };
      const next = moving ? regions.map((old) => (old.id === r.id ? r : old)) : [...regions, r];
      commit(next);
      select(r);
    }
    draft = null;
    start = null;
    moving = null;
    pointerId = null;
  }
  function update(patch: Partial<Region>) {
    if (!selectedRegion || busy) return;
    const r = { ...selectedRegion, ...patch };
    if (patch.intensity !== undefined || patch.size !== undefined || patch.kind !== undefined)
      r.intensityMode = 'blend';
    if (
      !['x', 'y', 'width', 'height', 'size', 'intensity'].every((k) =>
        Number.isFinite(r[k as keyof Region])
      )
    )
      return;
    r.x = Math.round(Math.max(0, Math.min(canvas.width - 1, r.x)));
    r.y = Math.round(Math.max(0, Math.min(canvas.height - 1, r.y)));
    r.width = Math.round(Math.max(1, Math.min(canvas.width - r.x, r.width)));
    r.height = Math.round(Math.max(1, Math.min(canvas.height - r.y, r.height)));
    r.size = Math.max(1, Math.min(r.intensityMode === 'blend' ? 800 : 100, r.size));
    r.intensity = Math.max(1, Math.min(100, r.intensity));
    commit(regions.map((old) => (old.id === r.id ? r : old)));
  }
  async function output(action: 'download' | 'upload' | 'link') {
    if (!image) return;
    busy = true;
    error = '';
    progress = 0;
    try {
      const out = document.createElement('canvas');
      drawStudio(out, image, regions);
      if (format === 'jpg') {
        const ctx = out.getContext('2d')!;
        ctx.globalCompositeOperation = 'destination-over';
        ctx.fillStyle = background;
        ctx.fillRect(0, 0, out.width, out.height);
      }
      const blob = await canvasBlob(out, format, quality);
      out.width = 0;
      const filename = (name.trim() || 'image').replace(/[<>:"/\\|?*\x00-\x1f]/g, '-');
      if (action === 'download') downloadBlob(blob, `${filename}.${format}`);
      else {
        if (blob.size > maxUploadMB * 1024 * 1024)
          throw new Error(
            `Export exceeds the ${maxUploadMB} MB upload limit. Try JPEG or WebP with lower quality.`
          );
        const result = await uploadStudio(
          blob,
          filename,
          format,
          action === 'link' ? 'unlisted' : 'private',
          (n) => (progress = n)
        );
        link = result.url;
        linkPublic = action === 'link';
        toast(
          action === 'link'
            ? 'Shareable image URL created.'
            : 'Edited image saved privately to your library.'
        );
        await refresh();
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  function keys(e: KeyboardEvent) {
    if (!active || busy || (e.target as HTMLElement)?.matches('input,textarea,select')) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      undo(e.shiftKey ? 1 : -1);
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's' && image) {
      e.preventDefault();
      void saveProject();
    }
    if (e.key === 'Delete' && selected) {
      commit(regions.filter((r) => r.id !== selected));
      selected = '';
    }
  }
  function paste(e: ClipboardEvent) {
    if (!active || busy || document.querySelector('[role="dialog"]')) return;
    const file = pastedImages(e)[0];
    if (file) {
      e.preventDefault();
      void openFile(file);
    }
  }
  async function pasteClipboard() {
    clipboardBusy = true;
    try {
      const files = await readClipboardImages();
      await openFile(files[0]);
      if (files.length > 1)
        toast('Opened the first clipboard image. The editor handles one image at a time.');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      clipboardBusy = false;
    }
  }
</script>

<svelte:window
  onkeydown={keys}
  onpaste={paste}
  onbeforeunload={(e) => {
    if (dirty) {
      e.preventDefault();
      e.returnValue = '';
    }
  }}
/>

<section class="studio" aria-label="Image editor">
  <header class="studio-heading">
    <div>
      <div class="eyebrow">A LITTLE LESS VISIBLE. A LOT MORE CONTROL.</div>
      <h1>Image editor</h1>
      <p>Blur a detail. Cover a block. Make it ready to share.</p>
    </div>
    <div class="actions">
      <button class="button" disabled={busy || clipboardBusy} onclick={pasteClipboard}>
        <Icon name="copy" />Paste image
      </button>
      <button class="button" disabled={busy} onclick={() => projectInput.click()}>
        <Icon name="folder" />Open project
      </button><button class="button primary" disabled={busy} onclick={() => input.click()}>
        <Icon name="plus" />Open image
      </button>
    </div>
  </header>
  <input
    class="file-input"
    bind:this={input}
    type="file"
    accept="image/*"
    aria-label="Open image file"
    onchange={() => {
      void openFile(input.files?.[0]);
      input.value = '';
    }}
  />
  <input
    class="file-input"
    bind:this={projectInput}
    type="file"
    accept=".json"
    aria-label="Open project file"
    onchange={() => {
      void restoreFile(projectInput.files?.[0]);
      projectInput.value = '';
    }}
  />
  {#if error}<div class="studio-error" role="alert">
      {error}<button aria-label="Dismiss error" onclick={() => (error = '')}>
        <Icon name="close" />
      </button>
    </div>{/if}
  <div class="studio-layout">
    <div class="work-area">
      <div class="studio-toolbar">
        <div class="actions">
          <button
            class:chosen={mode === 'draw'}
            disabled={busy}
            onclick={() => {
              mode = 'draw';
              selected = '';
            }}
          >
            <Icon name="square" size={16} />Draw region
          </button><button
            class:chosen={mode === 'select'}
            disabled={busy}
            onclick={() => (mode = 'select')}
          >
            <Icon name="move" size={16} />Select / move
          </button>
        </div>
        <div class="actions">
          <button aria-label="Undo" disabled={busy || cursor === 0} onclick={() => undo(-1)}>
            <Icon name="undo" />
          </button><button
            aria-label="Redo"
            disabled={busy || cursor === history.length - 1}
            onclick={() => undo(1)}
          >
            <Icon name="redo" />
          </button><button
            disabled={!image || busy}
            aria-pressed={compare}
            class:chosen={compare}
            onclick={() => (compare = !compare)}
          >
            <Icon name="compare" size={16} />Original
          </button>
        </div>
      </div>
      <div
        class="canvas-viewport"
        role="region"
        aria-label="Image canvas drop zone"
        ondragover={(e) => {
          e.preventDefault();
          e.stopPropagation();
        }}
        ondrop={(e) => {
          e.preventDefault();
          e.stopPropagation();
          void openFile(e.dataTransfer?.files[0]);
        }}
      >
        {#if image}
          <div
            class="canvas-size"
            style:width={zoom === 0 ? '100%' : `${(image.naturalWidth * zoom) / 100}px`}
            style:max-width={zoom === 0 ? `${image.naturalWidth}px` : 'none'}
          >
            <div
              class="canvas-wrap"
              style:aspect-ratio={`${image.naturalWidth} / ${image.naturalHeight}`}
            >
              <canvas
                bind:this={canvas}
                onpointerdown={down}
                onpointermove={move}
                onpointerup={up}
                onpointercancel={up}
                aria-label="Image editing canvas"
                class:selecting={mode === 'select'}
              ></canvas>
              {#if !compare}{#each displayRegions as r, i (r.id)}
                  <div
                    class="region-outline"
                    class:active={r.id === selected || r.id === draft?.id}
                    class:oval={r.shape === 'ellipse'}
                    style:left={`${(r.x / image.naturalWidth) * 100}%`}
                    style:top={`${(r.y / image.naturalHeight) * 100}%`}
                    style:width={`${(r.width / image.naturalWidth) * 100}%`}
                    style:height={`${(r.height / image.naturalHeight) * 100}%`}
                  >
                    <span>{i + 1}</span>
                  </div>
                {/each}{/if}
            </div>
          </div>
        {:else}<div class="studio-empty">
            <div class="empty-symbol"><Icon name="blur" size={42} /></div>
            <h2>A fresh canvas for your images.</h2>
            <p>
              Drop an image here, paste from your clipboard,<br />or start with something from your
              library.
            </p>
            <div class="actions">
              <button class="button primary" disabled={busy} onclick={() => input.click()}>
                <Icon name="upload" />Choose image
              </button><button class="button" disabled={busy} onclick={() => browse(true)}>
                <Icon name="grid" />Browse library
              </button>
            </div>
            <small>
              PNG, JPEG, WebP, GIF and other browser-supported images.<br />Up to 20 MB and 16
              megapixels. Animated images become a still frame.
            </small>
          </div>{/if}
      </div>
      <div class="canvas-footer">
        <span>
          {image
            ? `${image.naturalWidth} × ${image.naturalHeight} px · ${regions.length} regions`
            : 'Your image stays on this device until you upload it.'}
        </span>{#if image}<label>
            Zoom <select aria-label="Canvas zoom" bind:value={zoom}>
              <option value={0}>Fit</option><option value={50}>50%</option><option value={100}>
                100%
              </option><option value={150}> 150% </option><option value={200}>200%</option>
            </select>
          </label><button disabled={busy} onclick={() => browse(true)}>Browse library</button>{/if}
      </div>
      {#if image}<div class="project-bar">
          <label>
            Project name<input
              maxlength="200"
              bind:value={name}
              oninput={changed}
              disabled={busy}
            />
          </label>
          <div>
            <span aria-live="polite">
              {dirty ? 'Unsaved changes' : savedAt ? 'Saved in this browser' : 'Ready'}
            </span><button class="button" disabled={busy} onclick={saveProject}>
              <Icon name="storage" />Save project
            </button><button class="button" disabled={busy} onclick={backup}>
              <Icon name="download" />Project backup
            </button>
          </div>
        </div>{/if}
    </div>
    <aside class="studio-controls">
      <fieldset disabled={busy}>
        <legend>{selectedRegion ? 'Edit selected region' : 'New region'}</legend>
        <div class="effect-options">
          {#each Object.entries(labels) as [value, label]}<button
              class:chosen={kind === value}
              aria-pressed={kind === value}
              onclick={() => {
                kind = value as Region['kind'];
                update({ kind });
              }}
            >
              <Icon
                name={value === 'pixelate' ? 'grid' : value === 'solid' ? 'shield' : 'blur'}
                size={18}
              />{label}
            </button>{/each}
        </div>
        <label>
          Region shape<select
            aria-label="Region shape"
            bind:value={shape}
            onchange={() => update({ shape })}
          >
            <option value="rectangle">Rectangle / block</option><option value="ellipse">
              Oval / circle
            </option>
          </select>
        </label>
        {#if kind !== 'solid'}<label>
            {kind === 'pixelate' ? 'Block size' : 'Blur size'}
            <span>{size} px</span><input
              type="range"
              min="1"
              max="800"
              bind:value={size}
              onchange={() => update({ size })}
            />
          </label><label>
            Intensity <span>{intensity}%</span><input
              type="range"
              min="1"
              max="100"
              bind:value={intensity}
              onchange={() => update({ intensity })}
            />
          </label>
          <p class="control-hint">
            {selectedRegion && selectedRegion.intensityMode !== 'blend'
              ? 'This saved region uses the older effect. Adjust intensity or size to use independent controls.'
              : 'Size sets the spread in pixels. Intensity blends that effect with the original; 100% applies it fully.'}
          </p>{:else}<label>
            Cover color<input type="color" bind:value={color} onchange={() => update({ color })} />
          </label>{/if}
        {#if selectedRegion}<div class="geometry">
            {#each ['x', 'y', 'width', 'height'] as key}<label>
                {key === 'x'
                  ? 'Left'
                  : key === 'y'
                    ? 'Top'
                    : key === 'width'
                      ? 'Width'
                      : 'Height'}<input
                  type="number"
                  min={key === 'x' || key === 'y' ? 0 : 1}
                  value={selectedRegion[key as 'x' | 'y' | 'width' | 'height']}
                  onchange={(e) => update({ [key]: e.currentTarget.valueAsNumber })}
                />
              </label>{/each}
          </div>{/if}
        <p class="control-hint">
          {mode === 'draw'
            ? 'Drag across the image to draw a region. Select a region below to change its effect or size.'
            : 'Drag a region to move it. Use its width and height fields for precise sizing.'}
        </p>
        <p class="control-hint">
          Use solid cover for sensitive information. Blur and pixelation can leave details
          recognizable.
        </p>
      </fieldset>
      <div class="region-section">
        <h2>Regions <span>{regions.length}</span></h2>
        <div class="region-list">
          {#each regions as r, i (r.id)}<div class:chosen={selected === r.id}>
              <button
                disabled={busy}
                onclick={() => select(r)}
                aria-label={`Select region ${i + 1}`}
              >
                {i + 1}<span>{labels[r.kind]}<small>{r.width} × {r.height} px</small></span>
              </button><button
                aria-label={`Delete region ${i + 1}`}
                disabled={busy}
                onclick={() => {
                  commit(regions.filter((old) => old.id !== r.id));
                  if (selected === r.id) selected = '';
                }}
              >
                <Icon name="trash" size={16} />
              </button>
            </div>{:else}<p class="control-hint">Your regions will appear here.</p>{/each}
        </div>
        {#if image}<button
            class="button small"
            disabled={busy || regions.length >= 100}
            onclick={() => {
              const r: Region = {
                id: crypto.randomUUID(),
                kind,
                shape,
                x: 0,
                y: 0,
                width: image!.naturalWidth,
                height: image!.naturalHeight,
                size,
                intensity,
                intensityMode: 'blend',
                color
              };
              commit([...regions, r]);
              select(r);
            }}
          >
            Apply to whole image
          </button>{/if}
      </div>
      <fieldset disabled={busy || !image}>
        <legend>Export & share</legend>
        <div class="geometry">
          <label>
            Format<select
              aria-label="Export format"
              bind:value={format}
              onchange={() => (link = '')}
            >
              <option value="png">PNG</option><option value="jpg">JPEG</option><option value="webp">
                WebP
              </option>
            </select>
          </label>{#if format !== 'png'}<label>
              Quality<input
                type="number"
                min="1"
                max="100"
                bind:value={quality}
                onchange={() => {
                  quality = Math.max(1, Math.min(100, quality || 90));
                  link = '';
                }}
              />
            </label>{/if}
        </div>
        {#if format === 'jpg'}<label>
            Transparency background<input
              type="color"
              bind:value={background}
              onchange={() => (link = '')}
            />
          </label>{/if}<button class="button" onclick={() => output('download')}>
          <Icon name="download" />Download image
        </button><button class="button" disabled={!canUpload} onclick={() => output('upload')}>
          <Icon name="upload" />Upload to library
        </button><button
          class="button primary"
          disabled={!canUpload || !canShare}
          onclick={() => output('link')}
        >
          <Icon name="link" />Create image URL
        </button>
        <p class="control-hint">
          Uploads are private. Creating a URL uploads a separate edited image that anyone with the
          link can view.
        </p>
      </fieldset>
      {#if busy}<p role="status">{progress ? `Uploading · ${progress}%` : 'Working…'}</p>{/if}
      {#if link}<div class="link-result">
          <label>
            {linkPublic ? 'Shareable image URL' : 'Private image URL'}<input
              readonly
              value={link}
              onclick={(e) => e.currentTarget.select()}
            />
          </label><button
            class="button"
            onclick={async () => {
              try {
                await copy(link);
                toast('Image URL copied');
              } catch {
                error = 'Copy was blocked. Select and copy the URL above.';
              }
            }}
          >
            <Icon name="copy" />Copy URL
          </button>{#if !linkPublic}<small>Sign-in required to view.</small>{/if}
        </div>{/if}
    </aside>
  </div>
  {#if libraryOpen}<section class="saved-projects">
      <div class="section-heading">
        <h2>Choose from your library</h2>
        <button class="button" onclick={() => (libraryOpen = false)}>Close library</button>
      </div>
      <form
        class="actions"
        onsubmit={(e) => {
          e.preventDefault();
          void browse(true);
        }}
      >
        <input
          aria-label="Search library images"
          bind:value={query}
          placeholder="Search images…"
        /><button class="button" disabled={busy}>Search</button>
      </form>
      <div class="library-picks">
        {#each library as m}<button disabled={busy} onclick={() => openLibrary(m)}>
            <img src={thumb(m)} alt="" /><span>{m.title}</span>
          </button>{:else}<p>No images found.</p>{/each}
      </div>
      <div class="actions">
        <button
          class="button"
          disabled={busy || libraryPage === 0}
          onclick={() => {
            libraryPage--;
            void browse();
          }}
        >
          Previous
        </button><span>Page {libraryPage + 1}</span><button
          class="button"
          disabled={busy || (libraryPage + 1) * 24 >= libraryTotal}
          onclick={() => {
            libraryPage++;
            void browse();
          }}
        >
          Next
        </button>
      </div>
    </section>{/if}
  <section class="saved-projects">
    <div class="section-heading">
      <div>
        <h2>Saved projects</h2>
        <p>
          Stored in this browser for your account. Download a project backup to move devices or keep
          a permanent copy.
        </p>
      </div>
      <Icon name="collections" size={24} />
    </div>
    <div class="project-grid">
      {#each projects as p}<article>
          <Icon name="file" size={26} />
          <div>
            <h3>{p.name}</h3>
            <p>{p.regions.length} regions · {new Date(p.updated).toLocaleDateString()}</p>
          </div>
          <button class="button small" disabled={busy} onclick={() => open(p.source, p.name, p)}>
            Resume
          </button><button
            aria-label={`Delete project ${p.name}`}
            disabled={busy}
            onclick={() => removeProject(p)}
          >
            <Icon name="trash" size={16} />
          </button>
        </article>{:else}<p class="control-hint">
          Save your first project to pick up where you left off.
        </p>{/each}
    </div>
  </section>
</section>

<style>
  .studio {
    --panel: var(--surface);
    padding-bottom: 32px;
  }
  .studio-heading,
  .section-heading {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 20px;
    margin-bottom: 24px;
  }
  h1 {
    font-size: 36px;
    letter-spacing: -1.3px;
    margin: 8px 0;
  }
  h2 {
    font-size: 18px;
    margin: 0;
  }
  h3 {
    font-size: 15px;
    margin: 0 0 5px;
    overflow-wrap: anywhere;
  }
  p {
    color: var(--muted);
    line-height: 1.6;
    margin: 6px 0 0;
    font-size: 14px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .file-input {
    display: none;
  }
  .studio-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 290px;
    gap: 20px;
    align-items: start;
  }
  .work-area {
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: 14px;
    overflow: hidden;
    background: var(--surface);
  }
  .studio-toolbar {
    display: flex;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 12px;
    border-bottom: 1px solid var(--line);
  }
  .studio-toolbar button {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 9px;
    border-radius: 7px;
    font-size: 14px;
  }
  .chosen {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--accent);
  }
  .canvas-viewport {
    min-height: 480px;
    max-height: 75vh;
    overflow: auto;
    padding: 32px;
    background-color: var(--input);
    background-image: radial-gradient(var(--line) 1px, transparent 1px);
    background-size: 16px 16px;
  }
  .canvas-size {
    margin: auto;
    flex-shrink: 0;
  }
  .canvas-wrap {
    position: relative;
    box-shadow: 0 8px 35px #0003;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    touch-action: none;
    cursor: crosshair;
    background: repeating-conic-gradient(#ddd 0% 25%, #fff 0% 50%) 0 / 16px 16px;
  }
  canvas.selecting {
    cursor: move;
  }
  .region-outline {
    position: absolute;
    pointer-events: none;
    border: 1px dashed #fff9;
  }
  .region-outline.active {
    border: 2px solid var(--accent);
    box-shadow: 0 0 0 1px #0007;
  }
  .region-outline.oval {
    border-radius: 50%;
  }
  .region-outline span {
    position: absolute;
    top: 0;
    left: 0;
    font-size: 12px;
    color: #161020;
    background: #d6c8ff;
    padding: 1px 5px;
  }
  .studio-empty {
    min-height: 415px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
    gap: 16px;
  }
  .studio-empty h2 {
    font-size: 25px;
    letter-spacing: -0.6px;
  }
  .studio-empty p {
    font-size: 16px;
  }
  .empty-symbol {
    padding: 20px;
    border: 1px solid var(--line);
    border-radius: 20px;
    color: var(--accent);
    background: var(--surface);
  }
  small {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.7;
  }
  .canvas-footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    gap: 12px;
    font-size: 12px;
    color: var(--muted);
  }
  .canvas-footer label {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
  }
  .canvas-footer select {
    width: 80px;
    padding: 5px;
  }
  .project-bar {
    padding: 18px;
    border-top: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .project-bar > div {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .project-bar span {
    margin-right: auto;
    font-size: 13px;
    color: var(--muted);
  }
  .studio-controls {
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--surface);
    padding: 20px;
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    min-width: 0;
  }
  legend {
    padding: 0;
    font-size: 16px;
    font-weight: 600;
    margin-bottom: 16px;
  }
  label {
    display: block;
    margin: 12px 0;
    font-size: 14px;
    color: var(--muted);
  }
  label > span {
    float: right;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  input,
  select {
    width: 100%;
    margin-top: 7px;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--input);
    color: var(--text);
    padding: 9px;
    min-width: 0;
  }
  input[type='range'] {
    padding: 0;
    accent-color: var(--accent);
  }
  input[type='color'] {
    padding: 4px;
    height: 36px;
  }
  .effect-options {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .effect-options button {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 12px 5px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }
  .effect-options button.chosen {
    border-color: var(--accent);
  }
  .geometry {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 10px;
  }
  .control-hint {
    font-size: 13px;
    line-height: 1.6;
  }
  .region-section {
    border-block: 1px solid var(--line);
    padding: 18px 0;
    margin: 20px 0;
  }
  .region-section h2 {
    display: flex;
    justify-content: space-between;
    font-size: 15px;
  }
  .region-section h2 span {
    color: var(--muted);
  }
  .region-list {
    max-height: 240px;
    overflow: auto;
    margin: 12px 0;
  }
  .region-list > div {
    display: flex;
    align-items: center;
    border-radius: 7px;
  }
  .region-list button:first-child {
    flex: 1;
    text-align: left;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px;
    font-size: 14px;
  }
  .region-list small {
    display: block;
  }
  .region-list button:last-child {
    padding: 8px;
  }
  fieldset > .button {
    width: 100%;
    margin-top: 10px;
    justify-content: center;
  }
  .studio-error {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 14px;
    margin-bottom: 16px;
    border: 1px solid var(--danger);
    border-radius: 8px;
    color: var(--danger);
  }
  .link-result {
    overflow-wrap: anywhere;
    padding-top: 15px;
  }
  .link-result input {
    font-size: 13px;
  }
  .saved-projects {
    margin-top: 30px;
    padding-top: 24px;
    border-top: 1px solid var(--line);
  }
  .project-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 12px;
  }
  .project-grid article {
    display: flex;
    align-items: center;
    gap: 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 16px;
    background: var(--surface);
  }
  .project-grid article > div {
    flex: 1;
    min-width: 0;
  }
  .project-grid p {
    font-size: 12px;
  }
  .library-picks {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 12px;
    margin: 16px 0;
  }
  .library-picks button {
    min-width: 0;
    text-align: left;
  }
  .library-picks img {
    width: 100%;
    height: 100px;
    object-fit: cover;
    border-radius: 8px;
  }
  .library-picks span {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 13px;
    margin-top: 8px;
  }
  form input {
    flex: 1;
    width: auto;
    margin: 0;
  }
  @media (max-width: 1150px) {
    .studio-layout {
      grid-template-columns: minmax(0, 1fr) 260px;
      gap: 12px;
    }
    .studio-controls {
      padding: 15px;
    }
    .studio-heading {
      align-items: flex-start;
      flex-direction: column;
    }
    .canvas-viewport {
      padding: 16px;
    }
  }
  @media (max-width: 800px) {
    .studio-layout {
      grid-template-columns: 1fr;
    }
    .canvas-viewport {
      min-height: 300px;
      padding: 12px;
    }
    .studio-empty {
      min-height: 320px;
    }
    .studio-empty h2 {
      font-size: 21px;
    }
    .studio-empty p {
      font-size: 14px;
    }
    .studio-toolbar {
      padding: 8px;
    }
    .section-heading {
      align-items: flex-start;
    }
    h1 {
      font-size: 30px;
    }
  }
</style>
