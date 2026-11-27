<script lang="ts">
  import Icon from './Icon.svelte';
  import PwaSettings from './PwaSettings.svelte';
  import { themes } from './themes';
  let {
    theme = $bindable(),
    motion = $bindable(),
    density = $bindable(),
    accent = $bindable(),
    spacing = $bindable(),
    intensity = $bindable(),
    transparency = $bindable(),
    effects = $bindable(),
    save
  }: {
    theme: string;
    motion: boolean;
    density: string;
    accent: string;
    spacing: number;
    intensity: string;
    transparency: number;
    effects: boolean;
    save: () => void;
  } = $props();
</script>

<h3>Set the mood</h3>
<p class="muted">A space that feels like yours.</p>
<div class="theme-grid expanded-themes">
  {#each themes as choice}<button
      class:active={theme === choice.id}
      onclick={() => (theme = choice.id)}
      aria-pressed={theme === choice.id}
    >
      <span style:background={choice.background}>
        <i style:background={choice.accent}></i><b></b><b></b>
      </span>
      <strong>
        {choice.name}{#if theme === choice.id}<Icon name="check" size={14} />{/if}
      </strong>
    </button>{/each}
</div>
<div class="setting-row">
  <div>
    <h4>Accent color</h4>
    <p>Your signature shade.</p>
  </div>
  <div class="accent-options">
    {#each ['#b7a1ff', '#90c7cb', '#dfb687', '#a7c799', '#e4a0b8'] as color}<button
        style:background={color}
        class:active={accent === color}
        aria-label={`Accent ${color}`}
        onclick={() => (accent = color)}
      >
        {#if accent === color}<Icon name="check" size={14} />{/if}
      </button>{/each}
    <input aria-label="Custom accent color" type="color" bind:value={accent} />
  </div>
</div>
<div class="setting-row">
  <div>
    <h4>Interface density</h4>
    <p>Choose how much room your controls need.</p>
  </div>
  <div class="segmented">
    <button class:active={density === 'comfortable'} onclick={() => (density = 'comfortable')}>
      Comfortable
    </button><button class:active={density === 'compact'} onclick={() => (density = 'compact')}>
      Compact
    </button>
  </div>
</div>
<div class="setting-row">
  <div>
    <h4>Gallery spacing</h4>
    <p>Space between your images.</p>
  </div>
  <label class="preference-slider">
    <input
      aria-label="Gallery spacing"
      type="range"
      min="8"
      max="32"
      step="2"
      bind:value={spacing}
    /><output>{spacing}px</output>
  </label>
</div>
<div class="setting-row">
  <div>
    <h4>Interface animations</h4>
    <p>System reduced-motion preferences always take priority.</p>
  </div>
  <button
    class="toggle"
    class:active={motion}
    role="switch"
    aria-checked={motion}
    aria-label="Interface animations"
    onclick={() => (motion = !motion)}
  >
    <span></span>
  </button>
</div>
{#if motion}<div class="setting-row">
    <div>
      <h4>Animation intensity</h4>
      <p>Keep it quiet, or add a little movement.</p>
    </div>
    <div class="segmented">
      <button class:active={intensity === 'subtle'} onclick={() => (intensity = 'subtle')}>
        Subtle
      </button><button class:active={intensity === 'full'} onclick={() => (intensity = 'full')}>
        Full
      </button>
    </div>
  </div>{/if}
<div class="setting-row">
  <div>
    <h4>Transparency</h4>
    <p>Let the backdrop show through the navigation.</p>
  </div>
  <label class="preference-slider">
    <input
      aria-label="Interface transparency"
      type="range"
      min="0"
      max="40"
      step="5"
      bind:value={transparency}
    /><output>{transparency}%</output>
  </label>
</div>
<div class="setting-row">
  <div>
    <h4>Background effects</h4>
    <p>A soft glow behind your workspace.</p>
  </div>
  <button
    class="toggle"
    class:active={effects}
    role="switch"
    aria-checked={effects}
    aria-label="Background effects"
    onclick={() => (effects = !effects)}
  >
    <span></span>
  </button>
</div>
<div class="modal-actions">
  <button class="button primary" onclick={save}><Icon name="check" />Save preferences</button>
</div>
<PwaSettings />

<style>
  .expanded-themes {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .expanded-themes strong {
    font-size: 11px;
  }
  .accent-options input {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    padding: 0;
    border: 1px solid var(--line);
    cursor: pointer;
  }
  .preference-slider {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 200px;
  }
  .preference-slider input {
    width: 150px;
  }
  output {
    font-size: 11px;
    min-width: 35px;
    color: var(--muted);
  }
  @media (max-width: 600px) {
    .expanded-themes {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .preference-slider {
      min-width: 150px;
    }
    .preference-slider input {
      width: 110px;
    }
  }
</style>
