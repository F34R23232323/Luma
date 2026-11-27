<script module lang="ts">
  let activeModals = 0;
  let originalOverflow = '';
</script>

<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import Icon from './Icon.svelte';
  let {
    title,
    subtitle = '',
    close,
    children,
    wide = false,
    class: className = ''
  }: {
    title: string;
    subtitle?: string;
    close: () => void;
    children: Snippet;
    wide?: boolean;
    class?: string;
  } = $props();
  let el: HTMLDivElement;
  function portal(node: HTMLElement) {
    // Filtered/sticky ancestors establish containing blocks for fixed elements.
    // Dialogs belong to the viewport, including those launched from the top bar.
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      }
    };
  }
  onMount(() => {
    const previous = document.activeElement as HTMLElement;
    el?.focus();
    if (activeModals++ === 0) originalOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      if (--activeModals === 0) document.body.style.overflow = originalOverflow;
      if (document.activeElement === document.body || el?.contains(document.activeElement))
        previous?.focus();
    };
  });
  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      close();
    }
    if (e.key === 'Tab') {
      const els = Array.from(
        el.querySelectorAll<HTMLElement>(
          'button:not(:disabled),a[href],input,select,textarea,[tabindex="0"]'
        )
      ).filter((element) => element.tabIndex >= 0 && element.getClientRects().length > 0);
      const first = els[0],
        last = els[els.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last?.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first?.focus();
      }
    }
  }
</script>

<div
  use:portal
  class="modal-backdrop"
  transition:fade={{ duration: 140 }}
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) close();
  }}
>
  <div
    class:wide
    class={['modal', className]}
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    bind:this={el}
    onkeydown={keys}
    transition:fly={{ y: 14, duration: 180 }}
  >
    <div class="modal-header">
      <div>
        <h2>{title}</h2>
        {#if subtitle}<p>{subtitle}</p>{/if}
      </div>
      <button class="icon-button" aria-label="Close dialog" onclick={close}>
        <Icon name="close" />
      </button>
    </div>
    {@render children()}
  </div>
</div>
