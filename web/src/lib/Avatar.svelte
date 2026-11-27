<script lang="ts">
  let { name, image }: { name: string; image?: string | null } = $props();
  let failed = $state(false);
  $effect(() => {
    void image;
    failed = false;
  });
</script>

<span class="avatar-content" aria-hidden="true">
  {name
    .split(' ')
    .map((v) => v[0])
    .slice(0, 2)
    .join('')}{#if image && !failed}<img
      src={`/t/${encodeURIComponent(image)}.webp`}
      alt=""
      onerror={() => (failed = true)}
    />{/if}
</span>

<style>
  .avatar-content {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    position: relative;
    overflow: hidden;
    border-radius: inherit;
  }
  .avatar-content img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
