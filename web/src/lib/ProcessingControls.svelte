<script lang="ts">
  import { onDestroy } from 'svelte';
  import { bytes } from './types';
  import type { TransformOptions } from './transform-options';
  let {
    value = $bindable(),
    url,
    originalSize,
    animated = false
  }: { value: TransformOptions; url: string; originalSize: number; animated?: boolean } = $props();
  let busy = $state(false);
  let error = $state('');
  let measured = $state<{ url: string; size: number } | null>(null);
  let comparedUrl = $state('');
  let comparisons = $state<{ quality: number; url: string; size: number }[]>([]);
  const controls = [
    ['saturation', 'Saturation', -100, 200, 1],
    ['exposure', 'Exposure', -3, 3, 0.1],
    ['temperature', 'Temperature', -100, 100, 1],
    ['sharpen', 'Sharpen', 0, 10, 0.5],
    ['vignette', 'Vignette', 0, 100, 1],
    ['pixelate', 'Pixelation', 0, 128, 1],
    ['round', 'Rounded corners', 0, 400, 1],
    ['padding', 'Padding', 0, 300, 1]
  ] as const;
  function clear() {
    for (const item of comparisons) URL.revokeObjectURL(item.url);
    comparisons = [];
  }
  onDestroy(clear);
  async function measure(compare = false) {
    busy = true;
    error = '';
    clear();
    const requestedUrl = url;
    comparedUrl = requestedUrl;
    try {
      if (compare) {
        for (const quality of [50, 90]) {
          const target = new URL(requestedUrl, location.origin);
          target.searchParams.set('format', 'jpg');
          target.searchParams.set('quality', String(quality));
          const r = await fetch(target);
          if (!r.ok) throw new Error((await r.json()).error);
          const blob = await r.blob();
          comparisons.push({ quality, url: URL.createObjectURL(blob), size: blob.size });
        }
      } else {
        const r = await fetch(requestedUrl);
        if (!r.ok) throw new Error((await r.json()).error);
        const blob = await r.blob();
        measured = { url: requestedUrl, size: blob.size };
      }
    } catch (e) {
      error = (e as Error).message;
      clear();
    } finally {
      busy = false;
    }
  }
</script>

<details class="adjustment-details">
  <summary>Crop, effects & watermark</summary>
  <label class="option-check">
    <input type="checkbox" bind:checked={value.crop} />Crop source image
  </label>
  {#if value.crop}<div class="crop-grid">
      <label>Left<input type="number" min="0" max="16384" bind:value={value.x} /></label><label>
        Top<input type="number" min="0" max="16384" bind:value={value.y} />
      </label>
      <label>
        Crop width<input type="number" min="1" max="16384" bind:value={value.width} />
      </label><label>
        Crop height<input type="number" min="1" max="16384" bind:value={value.height} />
      </label>
    </div>
    <p class="form-hint">
      Crop coordinates use the original image’s pixels. Resizing follows cropping.
    </p>{/if}
  {#each controls as [key, label, min, max, step]}<label class="range-label">
      {label}<span>{value[key]}</span><input
        type="range"
        {min}
        {max}
        {step}
        bind:value={value[key]}
      />
    </label>{/each}
  <label class="option-check">
    <input type="checkbox" bind:checked={value.background} />Flatten onto a background
  </label>
  {#if value.background}<label class="colour-option">
      Background colour<input type="color" bind:value={value.color} />
    </label>{/if}
  <label>
    Watermark text<input maxlength="80" placeholder="Your signature" bind:value={value.watermark} />
  </label>
  {#if value.watermark}<label class="colour-option">
      Watermark colour<input type="color" bind:value={value.watermarkColor} />
    </label>
    <p class="form-hint">
      Use basic Latin letters, numbers and punctuation. The watermark is placed at the bottom right.
    </p>{/if}
  <label class="option-check">
    <input type="checkbox" bind:checked={value.dither} />Dither GIF colours
  </label>
  <p class="form-hint">
    Error diffusion reduces banding. GIF uses a limited palette and binary transparency. PNG and
    WebP keep full transparency; WebP output is lossless.
  </p>
</details>
<details class="adjustment-details">
  <summary>File size & quality comparison</summary>
  <div class="measure-actions">
    <button class="button small" disabled={busy} onclick={() => measure()}>
      {busy ? 'Processing…' : 'Measure output'}
    </button>{#if !animated}<button
        class="button small"
        disabled={busy}
        onclick={() => measure(true)}
      >
        Compare JPG quality
      </button>{/if}
  </div>
  {#if measured && measured.url === url}<p class="output-size">
      {bytes(measured.size)}<span>
        {Math.round((measured.size / originalSize) * 100)}% of the original file size
      </span>
    </p>{/if}
  {#if error}<p role="alert" class="form-error">{error}</p>{/if}
  {#if comparisons.length && comparedUrl === url}<div class="quality-comparisons">
      {#each comparisons as item}<figure>
          <img src={item.url} alt={`JPEG at ${item.quality}% quality`} />
          <figcaption>{item.quality}% · {bytes(item.size)}</figcaption>
        </figure>{/each}
    </div>{/if}
  <p class="form-hint">
    Sizes are measured from actual encoded files with your current adjustments.
  </p>
</details>

<style>
  .option-check {
    display: flex;
    gap: 10px;
    align-items: center;
    margin: 16px 0;
    font-size: 12px;
  }
  .option-check input {
    width: 16px;
    flex-shrink: 0;
  }
  .crop-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .crop-grid input {
    min-width: 0;
  }
  .colour-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
  }
  .colour-option input {
    width: 42px;
    height: 32px;
    padding: 3px;
  }
  .measure-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    margin-top: 16px;
  }
  .quality-comparisons {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-top: 14px;
  }
  .quality-comparisons figure {
    margin: 0;
  }
  .quality-comparisons img {
    width: 100%;
    height: 120px;
    object-fit: contain;
    background: var(--surface);
    border-radius: 8px;
  }
  .quality-comparisons figcaption {
    font-size: 11px;
    color: var(--muted);
    margin-top: 8px;
  }
  .output-size {
    font-size: 18px;
  }
  .output-size span {
    display: block;
    color: var(--muted);
    font-size: 11px;
    margin-top: 6px;
  }
</style>
