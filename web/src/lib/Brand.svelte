<script lang="ts">
  import { branding, brandAsset } from './branding';
  let { compact = false }: { compact?: boolean } = $props();
</script>

<img
  src={$branding.logo ? brandAsset($branding.logo) : '/favicon.svg'}
  alt=""
  class:custom={$branding.logo !== null}
/>
{#if !compact}<span class="brand-name">
    {$branding.name.toLowerCase()}<span class="brand-dot"></span>
  </span>{/if}

<style>
  img {
    width: 30px;
    height: 30px;
    object-fit: contain;
  }
  img.custom {
    width: auto;
    max-width: 90px;
    max-height: 38px;
  }
  .brand-name {
    display: inline-flex;
    align-items: baseline;
    font-size: inherit;
    letter-spacing: inherit;
  }
</style>
