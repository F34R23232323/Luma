<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import Comments from './Comments.svelte';
  import { onMount, untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import Editor from './Editor.svelte';
  import Versions from './Versions.svelte';
  import ShareDialog from './ShareDialog.svelte';
  import Comparison from './Comparison.svelte';
  import ProcessingControls from './ProcessingControls.svelte';
  import { defaultTransforms, transformParams } from './transform-options';
  import {
    api,
    bytes,
    date,
    direct,
    refreshImageSlug,
    copy,
    type Media,
    type Folder,
    type Collection
  } from './types';
  let {
    image,
    transitionName = '',
    slideshow = $bindable(false),
    slideshowSeconds = $bindable(5),
    fullscreen = $bindable(false),
    folders,
    collections,
    close,
    changed,
    removed,
    previous,
    next,
    toast
  }: {
    image: Media;
    transitionName?: string;
    slideshow?: boolean;
    slideshowSeconds?: number;
    fullscreen?: boolean;
    folders: Folder[];
    collections: Collection[];
    close: () => void;
    changed: () => void;
    removed: (m: Media) => void;
    previous: () => void;
    next: () => void;
    toast: (s: string) => void;
  } = $props();
  let tab = $state('adjust');
  let width = $state(untrack(() => image.width));
  let height = $state(untrack(() => image.height));
  let locked = $state(true);
  let filter = $state('original');
  let format = $state(untrack(() => image.extension));
  let quality = $state(95);
  let rotate = $state(0);
  let flip = $state(false);
  let blur = $state(0);
  let brightness = $state(0);
  let contrast = $state(0);
  let fit = $state('contain');
  let advanced = $state(false);
  let extra = $state(untrack(() => defaultTransforms(image.width, image.height)));
  let flipVertical = $state(false);
  let preview = $state(untrack(() => direct(image)));
  let pending = $state(false);
  let imageError = $state('');
  let title = $state(untrack(() => image.title));
  let customSlug = $state(untrack(() => image.custom_slug || ''));
  onMount(() => {
    const target = image;
    const initialSlug = customSlug;
    void refreshImageSlug(target)
      .then(() => {
        if (image === target && customSlug === initialSlug) customSlug = target.custom_slug || '';
      })
      .catch((error) => toast((error as Error).message));
  });
  let addingCollection = $state('');
  let description = $state(untrack(() => image.description));
  let tags = $state(untrack(() => image.tags.join(', ')));
  let shareFormat = $state('Link');
  let shareDialog = $state(false);
  let sharedUrl = $state('');
  let shortUrl = $state('');
  let shareCanTransform = $state(true);
  let gifBusy = $state(false);
  let editor = $state(false);
  let versions = $state(false);
  let zoom = $state(1);
  let offset = $state({ x: 0, y: 0 });
  let stage: HTMLDivElement;
  let previewImage: HTMLImageElement;
  let background = $state('checker');
  let customBackground = $state('#17181e');
  let compareOriginal = $state(false);
  let comparison = $state(false);
  let clipboardBusy = $state(false);
  const pointers = new Map<number, { x: number; y: number }>();
  let gesture = { x: 0, y: 0, time: 0, multiple: false };
  function fitPreview() {
    zoom = 1;
    offset = { x: 0, y: 0 };
  }
  function actualPixels() {
    if (previewImage?.clientWidth) {
      zoom = previewImage.naturalWidth / previewImage.clientWidth;
      offset = { x: 0, y: 0 };
    }
  }
  function pointerDown(e: PointerEvent) {
    if (e.button !== 0) return;
    if (!pointers.size) gesture = { x: e.clientX, y: e.clientY, time: Date.now(), multiple: false };
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size > 1) gesture.multiple = true;
    stage.setPointerCapture(e.pointerId);
  }
  function pointerMove(e: PointerEvent) {
    const old = pointers.get(e.pointerId);
    if (!old) return;
    const before = [...pointers.values()];
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    const after = [...pointers.values()];
    if (before.length >= 2) {
      const distance = (p: typeof before) => Math.hypot(p[0].x - p[1].x, p[0].y - p[1].y);
      const previousDistance = distance(before);
      if (previousDistance < 2) return;
      const newZoom = Math.max(0.25, Math.min(32, (zoom * distance(after)) / previousDistance));
      const r = stage.getBoundingClientRect();
      const ox = (before[0].x + before[1].x) / 2 - r.left - r.width / 2,
        oy = (before[0].y + before[1].y) / 2 - r.top - r.height / 2;
      const nx = (after[0].x + after[1].x) / 2 - r.left - r.width / 2,
        ny = (after[0].y + after[1].y) / 2 - r.top - r.height / 2;
      offset = {
        x: ((offset.x - ox) * newZoom) / zoom + nx,
        y: ((offset.y - oy) * newZoom) / zoom + ny
      };
      zoom = newZoom;
    } else if (zoom > 1)
      offset = { x: offset.x + e.clientX - old.x, y: offset.y + e.clientY - old.y };
  }
  function pointerUp(e: PointerEvent) {
    if (!pointers.has(e.pointerId)) return;
    pointers.delete(e.pointerId);
    const dx = e.clientX - gesture.x,
      dy = e.clientY - gesture.y;
    if (
      !pointers.size &&
      e.type !== 'pointercancel' &&
      e.pointerType === 'touch' &&
      !gesture.multiple &&
      zoom <= 1 &&
      Date.now() - gesture.time < 800 &&
      Math.abs(dx) > 70 &&
      Math.abs(dx) > Math.abs(dy) * 2
    ) {
      if (dx < 0) next();
      else previous();
    }
  }
  async function copyPixels() {
    clipboardBusy = true;
    try {
      if (!navigator.clipboard?.write || typeof ClipboardItem === 'undefined')
        throw new Error(
          'Image clipboard is unavailable in this browser. Download the image instead.'
        );
      const response = await fetch(resultURL);
      if (!response.ok) throw new Error('The preview could not be copied.');
      const bitmap = await createImageBitmap(await response.blob());
      try {
        if (bitmap.width * bitmap.height > 16000000)
          throw new Error(
            'Clipboard images are limited to 16 megapixels. Resize the shared variant or download the image.'
          );
        const canvas = document.createElement('canvas');
        canvas.width = bitmap.width;
        canvas.height = bitmap.height;
        canvas.getContext('2d')!.drawImage(bitmap, 0, 0);
        const blob = await new Promise<Blob | null>((resolve) =>
          canvas.toBlob(resolve, 'image/png')
        );
        if (!blob) throw new Error('Image clipboard conversion failed.');
        await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
        toast(image.frames > 1 ? 'First animation frame copied as PNG' : 'Image copied as PNG');
      } finally {
        bitmap.close();
      }
    } catch (e) {
      toast((e as Error).message);
    } finally {
      clipboardBusy = false;
    }
  }
  $effect(() => {
    if (!slideshow || editor || comparison || versions || shareDialog) return;
    const timer = setInterval(
      () => {
        if (!document.hidden) next();
      },
      Math.max(2, slideshowSeconds) * 1000
    );
    return () => clearInterval(timer);
  });
  let showInfo = $state(false);
  const presets = [
    ['original', 'Original', 'none'],
    ['dramatic', 'Dramatic', 'contrast(1.3) brightness(.85)'],
    ['noir', 'Noir', 'grayscale(1) contrast(1.25)'],
    ['sepia', 'Sepia', 'sepia(1)'],
    ['warm', 'Warm', 'sepia(.25) saturate(1.1)'],
    ['cool', 'Cool', 'hue-rotate(15deg) saturate(.8)'],
    ['vivid', 'Vivid', 'saturate(1.5) contrast(1.05)'],
    ['fade', 'Fade', 'contrast(.78) brightness(1.15)'],
    ['cinematic', 'Cinematic', 'sepia(.2) contrast(1.2)'],
    ['vintage', 'Vintage', 'sepia(.5) contrast(.85)'],
    ['retro', 'Retro', 'sepia(.35) saturate(1.4)'],
    ['matte', 'Matte', 'contrast(.85) brightness(1.08)'],
    ['contrast', 'Contrast', 'contrast(1.5)'],
    ['glow', 'Soft glow', 'brightness(1.1) blur(.5px)']
  ];
  const params = $derived.by(() => {
    const p = new URLSearchParams();
    if (width !== image.width) p.set('w', String(width));
    if (height !== image.height) p.set('h', String(height));
    if (width !== image.width || height !== image.height) p.set('fit', fit);
    if (filter !== 'original') p.set('filter', filter);
    if (format !== image.extension) p.set('format', format);
    if (format === 'jpg' && quality !== 95) p.set('quality', String(quality));
    if (rotate) p.set('rotate', String(rotate));
    if (flip || flipVertical)
      p.set('flip', flip && flipVertical ? 'both' : flip ? 'horizontal' : 'vertical');
    if (blur) p.set('blur', String(blur));
    if (brightness) p.set('brightness', String(brightness));
    if (contrast) p.set('contrast', String(contrast));
    transformParams(extra, p);
    return p.toString();
  });
  const resultURL = $derived(`${direct(image, format)}${params ? '?' + params : ''}`);
  const shareURL = $derived.by(() => {
    const u = new URL(
      resultURL,
      typeof location !== 'undefined' ? location.origin : 'http://localhost:3000'
    );
    if (sharedUrl) {
      const token = new URL(sharedUrl).searchParams.get('share');
      if (token) u.searchParams.set('share', token);
    }
    return u.toString();
  });
  $effect(() => {
    const url = resultURL;
    const timer = setTimeout(() => {
      if (preview !== url) {
        pending = true;
        imageError = '';
        preview = url;
      }
    }, 350);
    return () => clearTimeout(timer);
  });
  onMount(() => {
    void fetch(`/api/v1/public/${image.id}/visit`, { method: 'POST' }).catch(() => {});
    const before = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => (document.body.style.overflow = before);
  });
  function resize(dimension: 'width' | 'height', v: number) {
    if (!Number.isFinite(v) || v < 1) return;
    if (dimension === 'width') {
      width = Math.min(v, 8192);
      if (locked) height = Math.round((width * image.height) / image.width);
    } else {
      height = Math.min(v, 8192);
      if (locked) width = Math.round((height * image.width) / image.height);
    }
  }
  function reset() {
    width = image.width;
    height = image.height;
    filter = 'original';
    format = image.extension;
    quality = 95;
    rotate = 0;
    flip = false;
    flipVertical = false;
    fit = 'contain';
    extra = defaultTransforms(image.width, image.height);
    blur = 0;
    brightness = 0;
    contrast = 0;
    toast('Adjustments reset');
  }
  async function patch(p: Record<string, unknown>) {
    try {
      Object.assign(image, await api<Media>(`/images/${image.id}`, 'PATCH', p));
      changed();
      toast('Image details saved');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function copyLink() {
    try {
      const resolveLink = async () => {
        const target = image;
        await refreshImageSlug(target);
        if (image !== target) throw new Error('The selected image changed. Copy its link again.');
        if (sharedUrl && !shareCanTransform && params) {
          throw new Error('Reset adjustments or create a link that permits transformations.');
        }
        let value = shareURL;
        const viewer = new URL(`/view/${image.id}`, location.origin);
        if (sharedUrl)
          viewer.searchParams.set('share', new URL(sharedUrl).searchParams.get('share')!);
        const safeTitle = image.title.replace(/[\[\]<>"&]/g, '');
        if (shareFormat === 'Markdown') value = `![${safeTitle}](${value})`;
        if (shareFormat === 'HTML')
          value = `<img src="${value.replaceAll('&', '&amp;')}" alt="${safeTitle}" width="${width}" height="${height}" />`;
        if (shareFormat === 'BBCode') value = `[img]${value}[/img]`;
        if (shareFormat === 'Viewer') value = viewer.toString();
        if (shareFormat === 'Short') value = shortUrl;
        if (shareFormat === 'Thumbnail') {
          const thumbnail = new URL(`/t/${image.id}.webp`, location.origin);
          const token = new URL(shareURL).searchParams.get('share');
          if (token) thumbnail.searchParams.set('share', token);
          value = thumbnail.toString();
        }
        if (shareFormat === 'Embed')
          value = `<a href="${viewer.toString().replaceAll('&', '&amp;')}"><img src="${shareURL.replaceAll('&', '&amp;')}" alt="${safeTitle}" /></a>`;
        if (shareFormat === 'Responsive') {
          const sources = [640, 1280].map((size) => {
            const source = new URL(shareURL);
            source.searchParams.delete('h');
            source.searchParams.delete('scale');
            source.searchParams.set('w', String(Math.min(size, image.width)));
            return `<source media="(max-width: ${size}px)" srcset="${source.toString().replaceAll('&', '&amp;')}" />`;
          });
          value = `<picture>${sources.join('')}<img src="${shareURL.replaceAll('&', '&amp;')}" alt="${safeTitle}" style="max-width:100%;height:auto" loading="lazy" /></picture>`;
        }
        return value;
      };
      await copy(resolveLink());
      toast(
        image.visibility === 'private' && !sharedUrl
          ? 'Private link copied · sign-in required'
          : 'Share link copied'
      );
    } catch (error) {
      toast((error as Error).message || 'The link could not be copied.');
    }
  }
  async function gif(download = false) {
    gifBusy = true;
    try {
      const target = image;
      await refreshImageSlug(target);
      if (image !== target) return;
      const url = new URL(direct(target, 'gif'), location.origin);
      if (sharedUrl) url.searchParams.set('share', new URL(sharedUrl).searchParams.get('share')!);
      const response = await fetch(url);
      if (!response.ok) {
        const r = await response.json();
        throw new Error(r.error);
      }
      if (download) {
        const blob = await response.blob();
        const local = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = local;
        a.download = `${image.title}.gif`;
        a.click();
        setTimeout(() => URL.revokeObjectURL(local), 1000);
        toast('GIF downloaded');
      } else {
        await copy(url.toString());
        toast(
          image.visibility === 'private' && !sharedUrl
            ? 'GIF URL copied · this image is private'
            : 'GIF URL copied. Ready to share.'
        );
      }
    } catch (e) {
      toast((e as Error).message);
    } finally {
      gifBusy = false;
    }
  }
  function keys(e: KeyboardEvent) {
    if (
      (e.target as HTMLElement).matches('input,textarea,select') ||
      editor ||
      comparison ||
      versions ||
      shareDialog
    )
      return;
    if (e.key === 'Escape') {
      if (fullscreen) {
        fullscreen = false;
        zoom = 1;
        offset = { x: 0, y: 0 };
      } else close();
    }
    if (e.key === ' ' && !(e.target as HTMLElement).closest('button,a')) {
      e.preventDefault();
      slideshow = !slideshow;
    }
    if (e.key === '1') actualPixels();
    if (e.key === 'ArrowRight') next();
    if (e.key === 'ArrowLeft') previous();
    if (e.key === 'f') patch({ favorite: !image.favorite });
    if (e.key === '0') {
      zoom = 1;
      offset = { x: 0, y: 0 };
    }
  }
</script>

<svelte:window onkeydown={keys} />
<div class="viewer" class:fullscreen inert={editor || comparison || versions || shareDialog}>
  <header class="viewer-header">
    <button class="button ghost" onclick={close}><Icon name="left" />Back to library</button>
    <div class="viewer-file">
      <Icon name="image" /><span>{image.title}</span><span class="file-badge">
        {image.extension.toUpperCase()}
      </span>
    </div>
    <div class="viewer-header-actions">
      <button
        class="icon-button"
        aria-label={slideshow ? 'Pause slideshow' : 'Start slideshow'}
        aria-pressed={slideshow}
        onclick={() => (slideshow = !slideshow)}
      >
        <Icon name={slideshow ? 'pause' : 'play'} />
      </button>
      <select
        use:customSelect={slideshowSeconds}
        class="slideshow-speed"
        aria-label="Slideshow interval"
        bind:value={slideshowSeconds}
      >
        {#each [2, 5, 10, 30] as seconds}<option value={seconds}>{seconds}s</option>{/each}
      </select>
      <button class="icon-button" aria-label="Previous image" onclick={previous}>
        <Icon name="left" />
      </button><button class="icon-button" aria-label="Next image" onclick={next}>
        <Icon name="right" />
      </button><span class="divider"></span><button
        class="icon-button"
        aria-label="Close image viewer"
        onclick={close}
      >
        <Icon name="close" />
      </button>
    </div>
  </header>
  <div class="viewer-body">
    <section class="preview-side">
      <div class="preview-toolbar">
        <div class="pill"><span class="status-dot"></span>Original safely stored</div>
        <div>
          <button
            class="icon-button"
            aria-label="Zoom out"
            onclick={() => (zoom = Math.max(0.5, zoom - 0.25))}
          >
            <Icon name="zoomout" size={17} />
          </button><button
            class="zoom-label"
            onclick={() => {
              zoom = 1;
              offset = { x: 0, y: 0 };
            }}
          >
            {Math.round(zoom * 100)}%
          </button><button
            class="icon-button"
            aria-label="Zoom in"
            onclick={() => (zoom = Math.min(4, zoom + 0.25))}
          >
            <Icon name="zoom" size={17} />
          </button><button
            class="icon-button"
            aria-label="Toggle fullscreen preview"
            onclick={() => (fullscreen = !fullscreen)}
          >
            <Icon name={fullscreen ? 'minimize' : 'expand'} size={17} />
          </button>
        </div>
      </div>
      <div class="viewer-extra-controls">
        <button class="text-button" onclick={fitPreview}>Fit to screen</button><button
          class="text-button"
          onclick={actualPixels}
        >
          Actual pixels
        </button>
        <button
          class="text-button"
          class:active={compareOriginal}
          aria-pressed={compareOriginal}
          onclick={() => (compareOriginal = !compareOriginal)}
        >
          <Icon name="compare" size={14} />{compareOriginal
            ? 'Show adjustments'
            : 'Compare original'}
        </button>
        <label>
          Background<select
            use:customSelect={background}
            aria-label="Preview background"
            bind:value={background}
          >
            <option value="checker">Transparency grid</option><option value="#000000">
              Black
            </option><option value="#ffffff">White</option><option value="custom">Custom</option>
          </select>
        </label>{#if background === 'custom'}<input
            type="color"
            aria-label="Preview background colour"
            bind:value={customBackground}
          />{/if}
      </div>
      <div
        class="image-stage"
        style:view-transition-name={transitionName || 'none'}
        class:zoomed={zoom > 1}
        role="img"
        aria-label="Image preview. Drag to pan when zoomed."
        bind:this={stage}
        style:background={background === 'checker'
          ? undefined
          : background === 'custom'
            ? customBackground
            : background}
        onpointerdown={pointerDown}
        onpointermove={pointerMove}
        onpointerup={pointerUp}
        onpointercancel={pointerUp}
        ondblclick={() => (zoom === 1 ? actualPixels() : fitPreview())}
      >
        <img
          bind:this={previewImage}
          src={compareOriginal ? direct(image) : preview}
          alt={image.description || image.title}
          style:transform={`translate(${offset.x}px,${offset.y}px) scale(${zoom})`}
          onload={() => (pending = false)}
          onerror={() => {
            pending = false;
            imageError = image.moderation_blocked
              ? 'A moderator has blocked this image. Its original, previews, versions and share links are unavailable.'
              : 'This transformation could not be generated. Try smaller dimensions or reset adjustments.';
          }}
          draggable="false"
        />
        {#if pending}<span class="preview-loading">
            <Icon name="loader" class="spin" size={16} />Developing preview
          </span>{/if}{#if imageError}<div class="preview-error">
            <Icon name="error" />{imageError}{#if !image.moderation_blocked}<button
                class="button"
                onclick={reset}
              >
                Reset
              </button>{/if}
          </div>{/if}
        <div class="image-metadata">
          <span>
            <Icon name="image" size={14} />{image.width.toLocaleString()} × {image.height.toLocaleString()}
          </span><span>{image.extension.toUpperCase()}</span><span>{bytes(image.size)}</span>
        </div>
      </div>
      <div class="image-actionbar">
        <a class="button primary" href={`${resultURL}${params ? '&' : '?'}download=true`} download>
          <Icon name="download" />Download image
        </a><button
          class="icon-button"
          aria-label="Copy image pixels"
          disabled={clipboardBusy}
          onclick={copyPixels}
        >
          <Icon name={clipboardBusy ? 'loader' : 'copy'} class={clipboardBusy ? 'spin' : ''} />
        </button><button
          class="icon-button"
          aria-label="Compare images"
          onclick={() => (comparison = true)}
        >
          <Icon name="compare" />
        </button><button class="button gif-button" disabled={gifBusy} onclick={() => gif()}>
          <Icon name={gifBusy ? 'loader' : 'copy'} class={gifBusy ? 'spin' : ''} />{gifBusy
            ? 'Preparing…'
            : 'Copy as GIF'}<span class="tiny-badge">GIF</span>
        </button><span class="flex-spacer"></span><button
          class="icon-button"
          class:favorite={image.favorite}
          aria-label={image.favorite ? 'Remove favorite' : 'Add favorite'}
          onclick={() => patch({ favorite: !image.favorite })}
        >
          <Icon name="star" />
        </button><button
          class="icon-button"
          aria-label="Edit image"
          disabled={image.frames > 1}
          title={image.frames > 1
            ? 'Editing animated images is not supported'
            : 'Save an edited copy'}
          onclick={() => (editor = true)}
        >
          <Icon name="brush" />
        </button><button
          class="icon-button"
          aria-label="Version history"
          onclick={() => (versions = true)}
        >
          <Icon name="history" />
        </button><button
          class="icon-button danger-text"
          aria-label="Move image to trash"
          onclick={() => removed(image)}
        >
          <Icon name="trash" />
        </button>
      </div>
      <div class="image-caption">
        <div>
          <h2>{image.title}</h2>
          <p>Added {date(image.created_at)}<span>·</span>{image.source} upload</p>
        </div>
        <div class="tags">
          {#each image.tags as tag}<span class="tag">
              <Icon name="tag" size={12} />{tag}
            </span>{/each}
        </div>
      </div>
    </section>
    <aside class="inspector">
      <div class="inspector-tabs">
        {#each [['adjust', 'Adjust'], ['details', 'Details'], ['share', 'Share']] as [key, label]}<button
            class:active={tab === key}
            onclick={() => (tab = key)}
          >
            {label}
          </button>{/each}
      </div>
      {#if tab === 'adjust'}
        <div class="inspector-content">
          <div class="section-heading">
            <h3>Make it your own</h3>
            <button class="text-button" onclick={reset}>
              <Icon name="reset" size={13} />Reset
            </button>
          </div>
          <p class="section-description">A fresh look. The same original.</p>
          {#if image.frames > 1}<p class="form-hint">
              All {image.frames} frames are preserved. Choose GIF or PNG (APNG) for animated output.
            </p>{/if}
          <div class="control-section">
            <h4>Resize</h4>
            <div class="dimension-controls">
              <label>
                Width<input
                  type="number"
                  min="1"
                  max="8192"
                  value={width}
                  onchange={(e) => resize('width', +e.currentTarget.value)}
                />
              </label><button
                class="link-lock"
                class:active={locked}
                aria-label="Lock aspect ratio"
                aria-pressed={locked}
                onclick={() => (locked = !locked)}
              >
                <Icon name={locked ? 'link' : 'unlink'} size={17} />
              </button><label>
                Height<input
                  type="number"
                  min="1"
                  max="8192"
                  value={height}
                  onchange={(e) => resize('height', +e.currentTarget.value)}
                />
              </label>
            </div>
            <div class="scale-controls">
              <span>Scale</span>
              <div class="segmented">
                {#each [1, 0.75, 0.5, 0.25] as s}<button
                    class:active={width === Math.round(image.width * s)}
                    onclick={() => {
                      width = Math.round(image.width * s);
                      height = Math.round(image.height * s);
                    }}
                  >
                    {s * 100}%
                  </button>{/each}
              </div>
            </div>
            <small>
              Original: {image.width.toLocaleString()} × {image.height.toLocaleString()} px
            </small>
          </div>
          <div class="control-section">
            <div class="section-heading">
              <h4>Color & mood</h4>
              <span class="muted">{presets.find((p) => p[0] === filter)?.[1]}</span>
            </div>
            <div class="filter-grid">
              {#each presets.slice(0, advanced ? 14 : 8) as [value, label, css]}<button
                  class:active={filter === value}
                  class="filter-card"
                  onclick={() => (filter = value)}
                  aria-pressed={filter === value}
                >
                  <div>
                    <img
                      src={direct(image)}
                      alt=""
                      style:filter={css}
                      loading="lazy"
                    />{#if filter === value}<span><Icon name="check" size={12} /></span>{/if}
                  </div>
                  <span>{label}</span>
                </button>{/each}
            </div>
            <button class="text-button show-more" onclick={() => (advanced = !advanced)}>
              {advanced ? 'Fewer presets' : 'Explore all 14 presets'}<Icon name="down" size={14} />
            </button>
          </div>
          <div class="control-section">
            <h4>Output format</h4>
            <div class="segmented full">
              {#each image.frames > 1 ? ['png', 'gif'] : ['jpg', 'png', 'webp', 'gif'] as f}<button
                  class:active={format === f}
                  onclick={() => (format = f)}
                >
                  {f.toUpperCase()}
                </button>{/each}
            </div>
            {#if format === 'jpg'}<label class="range-label">
                Quality <span>{quality}%</span><input
                  type="range"
                  min="10"
                  max="100"
                  bind:value={quality}
                />
              </label>{/if}{#if format === 'gif'}<p class="form-hint">
                GIF supports 256 colors and limited transparency. Discord client behavior can vary.
              </p>{/if}
          </div>
          <details class="adjustment-details">
            <summary>Fine adjustments<Icon name="filters" size={15} /></summary>
            <div class="transform-row">
              <button class="button" onclick={() => (rotate = (rotate + 90) % 360)}>
                <Icon name="rotate" />Rotate
              </button><button class="button" class:active={flip} onclick={() => (flip = !flip)}>
                <Icon name="flip" />Horizontal
              </button><button
                class="button"
                class:active={flipVertical}
                onclick={() => (flipVertical = !flipVertical)}
              >
                <Icon name="flip" />Vertical
              </button>
            </div>
            <label class="range-label">
              Brightness<span>{brightness}</span><input
                type="range"
                min="-100"
                max="100"
                bind:value={brightness}
              />
            </label><label class="range-label">
              Contrast<span>{contrast}</span><input
                type="range"
                min="-100"
                max="100"
                bind:value={contrast}
              />
            </label><label class="range-label">
              Blur<span>{blur}px</span><input
                type="range"
                min="0"
                max="20"
                step=".5"
                bind:value={blur}
              />
            </label><label>
              Fit mode<select use:customSelect={fit} bind:value={fit}>
                <option value="contain">Contain · preserve the whole image</option><option
                  value="cover"
                >
                  Cover · crop to fill
                </option><option value="fill">Stretch · exact dimensions</option><option
                  value="pad"
                >
                  Pad · exact canvas, preserve image
                </option>
              </select>
            </label>
          </details>
          <ProcessingControls
            bind:value={extra}
            url={resultURL}
            originalSize={image.size}
            animated={image.frames > 1}
          />
          <div class="safe-note">
            <Icon name="shield" size={16} />
            <p>Edits apply to your shared link.<br />Your original stays untouched.</p>
          </div>
          <button class="button primary full" onclick={copyLink}>
            <Icon name="copy" />Copy image link
          </button>
        </div>
      {:else if tab === 'details'}<div class="inspector-content">
          <h3>The little details</h3>
          <p class="section-description">Give your image some context.</p>
          <label>Title<input bind:value={title} maxlength="180" /></label><label>
            Description<textarea
              bind:value={description}
              maxlength="4000"
              placeholder="What's the story behind this image?"
              rows="3"></textarea>
          </label><label>
            Tags<input bind:value={tags} placeholder="Nature, inspiration, photography" />
          </label><button
            class="button primary full"
            onclick={() =>
              patch({
                title,
                description,
                tags: tags
                  .split(',')
                  .map((v) => v.trim())
                  .filter(Boolean)
              })}
          >
            Save details
          </button>
          <div class="control-section">
            <label>
              Folder<select
                use:customSelect={undefined}
                value={image.folder_id || ''}
                onchange={(e) =>
                  patch(
                    e.currentTarget.value
                      ? { folder_id: e.currentTarget.value }
                      : { clear_folder: true }
                  )}
              >
                <option value="">Library root</option>{#each folders as f}<option value={f.id}>
                    {f.name}
                  </option>{/each}
              </select>
            </label><label>
              Add to collection<select
                use:customSelect={addingCollection}
                bind:value={addingCollection}
                onchange={async (e) => {
                  if (e.currentTarget.value) {
                    await api(`/collections/${e.currentTarget.value}/images`, 'POST', {
                      image_ids: [image.id]
                    });
                    toast('Added to collection');
                    changed();
                    addingCollection = '';
                  }
                }}
              >
                <option value="" disabled>
                  Choose a collection
                </option>{#each collections as c}<option value={c.id}>{c.name}</option>{/each}
              </select>
            </label>
          </div>
          <div class="image-rating">
            <span>Rating</span>{#each [1, 2, 3, 4, 5] as n}<button
                class:filled={image.rating >= n}
                class="icon-button"
                aria-label={`Rate ${n} stars`}
                aria-pressed={image.rating === n}
                onclick={() => patch({ rating: image.rating === n ? 0 : n })}
              >
                <Icon name="star" size={18} />
              </button>{/each}<button
              class="text-button"
              onclick={() => patch({ pinned: !image.pinned })}
            >
              <Icon name="pin" size={15} />{image.pinned ? 'Pinned' : 'Pin image'}
            </button>
          </div>
          {#if image.metadata?.palette?.length}<div
              class="image-palette"
              aria-label="Image colour palette"
            >
              {#each image.metadata.palette as color}<button
                  style:background={color}
                  aria-label={`Copy colour ${color}`}
                  title={color}
                  onclick={async () => {
                    await navigator.clipboard.writeText(color);
                    toast(`${color} copied`);
                  }}
                ></button>{/each}
            </div>{/if}
          <dl class="metadata-list">
            <dt>Filename</dt>
            <dd>{image.filename}</dd>
            <dt>Original filename</dt>
            <dd>{image.original_filename || image.filename}</dd>
            <dt>Aspect ratio</dt>
            <dd>{(image.width / image.height).toFixed(3)} : 1</dd>
            <dt>Alpha channel</dt>
            <dd>{image.metadata?.alpha_channel ? 'Present' : 'None'}</dd>
            <dt>Colour profile</dt>
            <dd>{image.metadata?.color_profile || 'Indexing…'}</dd>
            <dt>Dimensions</dt>
            <dd>{image.width} × {image.height} px</dd>
            <dt>File size</dt>
            <dd>{bytes(image.size)}</dd>
            <dt>Format</dt>
            <dd>{image.mime}</dd>
            <dt>Uploaded</dt>
            <dd>{date(image.created_at)}</dd>
            <dt>Source</dt>
            <dd>{image.source}</dd>
            <dt>Frames</dt>
            <dd>{image.frames}</dd>
            <dt>HTTP requests</dt>
            <dd>{image.views}</dd>
            <dt>Downloads</dt>
            <dd>{image.downloads}</dd>
            <dt>SHA-256</dt>
            <dd class="hash">{image.sha256}</dd>
          </dl>
          {#if image.metadata?.exif && Object.keys(image.metadata.exif).length}<details
              class="private-metadata"
            >
              <summary>Private camera metadata</summary>
              <p>
                Only you can see these retained details. Delivered image files have this metadata
                removed.
              </p>
              <dl class="metadata-list">
                {#each Object.entries(image.metadata.exif) as [key, value]}<dt>{key}</dt>
                  <dd>{value}</dd>{/each}
              </dl>
            </details>{/if}
        </div>
      {:else}<div class="inspector-content">
          <h3>Good things are meant to be shared.</h3>
          <p class="section-description">The right link, for wherever it goes.</p>
          <label>
            Image visibility<select
              use:customSelect={undefined}
              value={image.visibility}
              onchange={(e) => patch({ visibility: e.currentTarget.value })}
            >
              <option value="private">Private · only you</option><option value="unlisted">
                Unlisted · anyone with the link
              </option><option value="public">Public</option>
            </select>
          </label>
          {#if image.visibility === 'public'}<label class="explore-choice">
              <input
                type="checkbox"
                checked={image.explore}
                onchange={(e) => patch({ explore: e.currentTarget.checked })}
              />Include in public Explore when enabled
            </label>{/if}
          <p class="form-hint">
            {image.visibility === 'private'
              ? 'Private links require your session. Create a secure share link to grant access.'
              : 'Anyone who has the direct link can access this image. Revoking a separate share does not disable this direct link.'}
          </p>
          <div class="control-section">
            <h4>Custom image URL</h4>
            <label>
              URL slug<input
                bind:value={customSlug}
                maxlength="80"
                placeholder="my-image"
                autocapitalize="none"
                spellcheck="false"
              />
            </label>
            <p class="form-hint slug-preview">
              /i/{customSlug.trim().toLowerCase() || image.id}.{image.extension}
            </p>
            <p class="form-hint">
              Letters, numbers, hyphens and underscores. Leave blank to remove the custom URL. Your
              original image link keeps working.
            </p>
            <button class="button full" onclick={() => patch({ custom_slug: customSlug })}>
              Save image URL
            </button>
          </div>
          <Comments image={image.id} {changed} />
          <div class="control-section">
            <h4>Copy a link</h4>
            <div class="share-options">
              {#each ['Link', 'Viewer', 'Short', 'Thumbnail', 'Markdown', 'HTML', 'BBCode', 'Embed', 'Responsive'] as f}<button
                  class:active={shareFormat === f}
                  disabled={(f === 'Short' && !shortUrl) ||
                    (f === 'Responsive' && !shareCanTransform)}
                  onclick={() => (shareFormat = f)}
                >
                  {f}
                </button>{/each}
            </div>
            <div class="copy-field">
              <input
                aria-label="Image URL"
                readonly
                value={shareURL}
                onclick={(e) => e.currentTarget.select()}
              /><button class="icon-button" aria-label="Copy image link" onclick={copyLink}>
                <Icon name="copy" size={16} />
              </button>
            </div>
            <button class="button primary full" onclick={copyLink}>
              <Icon name="copy" />Copy {shareFormat === 'Link' ? 'direct link' : shareFormat}
            </button>
          </div>
          <div class="control-section">
            <h4>A link with a little more control</h4>
            <p class="form-hint">
              Create a separate access link. Revoke it anytime in Shared links.
            </p>
            <button class="button full" onclick={() => (shareDialog = true)}>
              <Icon name="link" />Create a protected link
            </button>{#if sharedUrl}<div class="inline-success">
                <Icon name="check" size={16} />Your secure link is ready.
              </div>{/if}
          </div>
          <div class="gif-callout">
            <div class="section-heading">
              <span class="gif-label">GIF</span><button
                class="icon-button"
                aria-label="GIF conversion information"
                onclick={() => (showInfo = true)}
              >
                <Icon name="info" size={15} />
              </button>
            </div>
            <h4>One image. One GIF. Zero fuss.</h4>
            <p>A real GIF file, ready for your next conversation.</p>
            <button class="button full" disabled={gifBusy} onclick={() => gif()}>
              <Icon name={gifBusy ? 'loader' : 'copy'} class={gifBusy ? 'spin' : ''} />Copy GIF URL
            </button><button class="text-button full" disabled={gifBusy} onclick={() => gif(true)}>
              Download GIF
            </button>
          </div>
        </div>{/if}
    </aside>
  </div>
</div>
{#if showInfo}<Modal title="About GIF conversion" close={() => (showInfo = false)}>
    <p class="modal-copy">
      Luma creates a genuine GIF without changing your original or adding it to the gallery. Static
      images remain visually static. GIF has a 256-color palette and does not support full alpha
      transparency, so colors and transparent edges may differ. Discord saving and favorites have
      not been verified in a real Discord client; use Download GIF as a fallback.
    </p>
    <button class="button primary full" onclick={() => (showInfo = false)}>Got it</button>
  </Modal>{/if}
{#if editor}<Editor
    {image}
    close={() => (editor = false)}
    {toast}
    saved={(version) => {
      editor = false;
      if (version) versions = true;
      else changed();
    }}
  />{/if}

{#if shareDialog}<ShareDialog
    {image}
    {toast}
    close={() => (shareDialog = false)}
    created={(s) => {
      sharedUrl = s.url;
      shortUrl = s.short_url;
      shareCanTransform = s.allow_transform !== false;
      changed();
    }}
  />{/if}
{#if versions}<Versions {image} {toast} close={() => (versions = false)} />{/if}
{#if comparison}<Comparison {image} {toast} close={() => (comparison = false)} />{/if}

<style>
  .viewer-extra-controls {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    margin: 0 0 12px;
  }
  .viewer-extra-controls .text-button {
    font-size: 11px;
  }
  .viewer-extra-controls .active {
    color: var(--accent-ink, var(--accent));
  }
  .viewer-extra-controls label {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    font-size: 10px;
    color: var(--muted);
  }
  .viewer-extra-controls :is(select, :global(.custom-select-trigger)) {
    width: 140px;
    padding: 6px 28px 6px 8px;
    font-size: 10px;
  }
  .viewer-extra-controls input[type='color'] {
    width: 30px;
    height: 28px;
    padding: 2px;
  }
  .slideshow-speed {
    width: 67px;
    font-size: 11px;
    padding: 6px 24px 6px 8px;
  }
  .image-stage > img {
    will-change: transform;
  }
  @media (max-width: 600px) {
    .viewer-extra-controls {
      gap: 10px;
    }
    .viewer-extra-controls label {
      margin-left: 0;
    }
    .viewer-header-actions {
      gap: 3px;
    }
    .slideshow-speed {
      width: 55px;
      font-size: 10px;
    }
    .viewer-extra-controls :is(select, :global(.custom-select-trigger)) {
      width: 130px;
    }
  }
</style>
