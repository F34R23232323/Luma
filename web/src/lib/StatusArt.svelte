<script lang="ts">
  let { kind = '404' }: { kind?: string } = $props();
</script>

<svg viewBox="0 0 280 190" fill="none" aria-hidden="true">
  <ellipse cx="140" cy="169" rx="77" ry="10" fill="currentColor" opacity=".045" />
  <circle cx="140" cy="90" r="77" stroke="currentColor" opacity=".09" stroke-dasharray="3 9" />
  <g
    class="floating"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    {#if ['401', 'private', 'password'].includes(kind)}
      <rect x="92" y="77" width="96" height="72" rx="18" fill="currentColor" fill-opacity=".055" />
      <path d="M113 77V56a27 27 0 0 1 54 0v21" opacity=".55" />
      {#if kind === 'password'}<path
          d="M115 109h1m24 0h1m24 0h1"
          stroke-width="7"
        />{:else if kind === 'private'}<path
          d="M119 114s8-13 21-13 21 13 21 13-8 13-21 13-21-13-21-13Z"
        /><path d="m117 98 46 32" />{:else}<circle cx="140" cy="107" r="7" /><path
          d="M140 114v12"
        />{/if}
    {:else if kind === '403'}
      <path
        d="m140 29 54 22v46c0 32-54 59-54 59s-54-27-54-59V51Z"
        fill="currentColor"
        fill-opacity=".045"
      /><circle cx="140" cy="89" r="23" opacity=".6" /><path d="m124 73 32 32" />
    {:else if kind === '410'}
      <path
        d="M106 34h68m-68 120h68m-60-120c0 40 52 40 52 60s0 37 0 60m0-120c0 40-52 40-52 60v60"
        opacity=".65"
      /><path d="m119 140 21-24 21 24Z" fill="currentColor" fill-opacity=".12" /><path
        d="M140 88v11m0 9v1"
      />
    {:else if ['413', 'quota'].includes(kind)}
      <path d="m84 70 56-28 56 28-56 28Z" fill="currentColor" fill-opacity=".06" /><path
        d="M84 70v65l56 27 56-27V70M140 98v64"
        opacity=".6"
      />
      {#if kind === 'quota'}<path d="M102 51v-8m38-17V15m38 36v-8M114 122h52" />{:else}<path
          d="M106 29v23m68-23v23M98 37l8-8 8 8m52 0 8-8 8 8"
        />{/if}
    {:else if kind === '429'}
      <circle cx="140" cy="95" r="55" opacity=".6" /><path
        d="M140 60v37l23 16M130 24h20M140 24v16"
      /><path d="M94 49 82 37m104 12 12-12" opacity=".3" />
    {:else if ['502', 'offline'].includes(kind)}
      <path
        d="M68 91h36v37H68m144-74h-36v37h36M104 101h16m-16 17h16m56-54h-16m16 17h-16M68 109H47m165-36h21"
        opacity=".7"
      /><path d="m135 63 7-14m-3 87 8-15" />{#if kind === 'offline'}<path
          d="M111 27c17-12 41-12 58 0m-44 11c9-6 21-6 30 0m-48-27 65 42"
        />{/if}
    {:else if kind === '503'}
      <path d="M77 133h126M89 133l24-92h54l24 92M105 72h70m-78 28h86" opacity=".6" /><path
        d="m115 51 39 39m-47-10 39 39m-36 3 12 11m36-82 17 17"
      /><circle cx="140" cy="23" r="5" fill="currentColor" />
    {:else if kind === 'upload-failed'}
      <path d="M95 129H77a25 25 0 0 1-1-50 39 39 0 0 1 76-14 32 32 0 0 1 46 45" opacity=".6" /><path
        d="M139 143V91m-17 17 17-17 17 17"
      /><circle cx="197" cy="135" r="20" /><path d="m190 128 14 14m0-14-14 14" />
    {:else if kind === '415'}
      <path d="M106 32h54l26 27v91H94V32h12Zm54 0v28h26" opacity=".65" /><path
        d="m109 119 18-22 15 15 11-11 18 18"
        stroke-dasharray="4 6"
      /><circle cx="152" cy="84" r="6" /><path d="m75 67-10 7 10 7m130 21 10 7-10 7" />
    {:else if kind === '500'}
      <rect x="79" y="39" width="122" height="108" rx="15" opacity=".5" /><path
        d="m145 39-17 39 22 16-16 28 11 25M100 118l15-18m45 11 17 7"
      /><path d="m102 66 9 9m0-9-9 9m60 0 9 9m0-9-9 9" />
    {:else if kind === '400'}
      <rect x="91" y="33" width="99" height="124" rx="12" opacity=".5" /><path
        d="M112 60h56m-56 16h35m-35 48h20"
      /><circle cx="170" cy="117" r="24" /><path d="M170 104v16m0 9v1" />
    {:else}
      <rect
        x="71"
        y="47"
        width="138"
        height="100"
        rx="12"
        opacity=".3"
        transform="rotate(-9 140 97)"
      /><rect
        x="71"
        y="39"
        width="138"
        height="100"
        rx="12"
        opacity=".6"
        transform="rotate(5 140 89)"
      /><path d="m89 119 30-31 24 20 17-16 31 26" stroke-dasharray="4 7" /><circle
        cx="170"
        cy="67"
        r="9"
        opacity=".5"
      />
    {/if}
  </g>
  <g stroke="currentColor" stroke-linecap="round" opacity=".3">
    <path d="M46 51h8m-4-4v8M224 140h8m-4-4v8" /><circle cx="220" cy="36" r="3" /><circle
      cx="50"
      cy="136"
      r="2"
    />
  </g>
</svg>

<style>
  svg {
    width: 100%;
    max-width: 280px;
    display: block;
  }
  .floating {
    animation: float 5s ease-in-out infinite;
    transform-origin: center;
  }
  @keyframes float {
    50% {
      transform: translateY(-5px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .floating {
      animation: none;
    }
  }
</style>
