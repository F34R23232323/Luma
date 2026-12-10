import { fade as svelteFade, fly as svelteFly, type FadeParams, type FlyParams, type TransitionConfig } from 'svelte/transition';
import { cubicOut } from 'svelte/easing';

/** Read at interaction time so saved appearance and system preferences both apply. */
export function motionLevel(): 'off' | 'subtle' | 'full' {
  if (typeof document === 'undefined') return 'off';
  if (matchMedia('(prefers-reduced-motion: reduce)').matches || document.documentElement.dataset.motion === 'off') return 'off';
  return document.documentElement.dataset.motion === 'subtle' ? 'subtle' : 'full';
}

export function fade(node: Element, options: FadeParams = {}): TransitionConfig {
  const level = motionLevel();
  return svelteFade(node, { ...options, duration: level === 'off' ? 0 : level === 'subtle' ? 100 : options.duration ?? 180 });
}

export function fly(node: Element, options: FlyParams = {}): TransitionConfig {
  const level = motionLevel();
  if (level !== 'full') return fade(node, { duration: 100 });
  return svelteFly(node, { easing: cubicOut, ...options });
}

export function dialog(node: Element): TransitionConfig {
  if (motionLevel() !== 'full') return fade(node, { duration: 100 });
  const style = getComputedStyle(node);
  const transform = style.transform === 'none' ? '' : style.transform;
  const opacity = Number(style.opacity);
  return {
    duration: 260,
    easing: cubicOut,
    css: (t, u) => `opacity: ${t * opacity}; transform: ${transform} translateY(${18 * u}px) scale(${1 - 0.025 * u});`
  };
}
