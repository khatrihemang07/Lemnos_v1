<!-- A panel from the side on the Mac, a sheet from below on a phone that follows the finger. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { untrack } from 'svelte';
  import { useShell } from '../lib/shell.svelte';
  import Icon from './Icon.svelte';

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();
  const shell = useShell();
  let drag = $state(0);
  let from: number | null = null;
  let el = $state<HTMLDivElement>();

  $effect(() => {
    const back = document.activeElement as HTMLElement | null;
    const drop = shell.phone ? untrack(() => shell.back.push(onclose)) : undefined;
    el?.querySelector<HTMLElement>('button')?.focus({ preventScroll: true });
    return () => {
      untrack(() => drop?.());
      if (back?.isConnected) back.focus({ preventScroll: true });
    };
  });
  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopImmediatePropagation();
      onclose();
    } else if (e.key === 'Tab' && el) {
      const all = [...el.querySelectorAll<HTMLElement>('button, summary, a, input')];
      const next = all[(all.indexOf(document.activeElement as HTMLElement) + (e.shiftKey ? -1 : 1) + all.length) % all.length];
      e.preventDefault();
      next?.focus();
    }
  }
  function start(e: PointerEvent) {
    if ((e.target as Element).closest('button')) return;
    from = e.clientY;
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (from !== null) drag = Math.max(0, e.clientY - from);
  }
  function end() {
    if (from === null) return;
    from = null;
    if (drag > 96) onclose();
    else drag = 0;
  }
</script>

<svelte:window onkeydowncapture={keys} />

<div class="scrim" role="presentation" onclick={onclose}></div>
<div class="sheet" class:dragging={drag > 0} role="dialog" aria-modal="true" aria-label={title || 'Actions'} bind:this={el} style={shell.phone && drag ? `transform: translateY(${drag}px)` : ''}>
  <div class="head" role="presentation" onpointerdown={shell.phone ? start : undefined} onpointermove={move} onpointerup={end} onpointercancel={end}>
    <h2>{title}</h2>
    {#if !shell.phone}<button class="btn" onclick={onclose}><Icon name="close" />Close <span class="k">Esc</span></button>{/if}
  </div>
  <div class="body">{@render children()}</div>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 20; }
  .sheet { position: fixed; z-index: 21; display: flex; flex-direction: column; background: var(--plane); }
  :global(.lm.mac) .sheet { right: 0; top: 0; bottom: 0; width: 420px; max-width: 100%; box-shadow: var(--shadow); animation: side var(--sheet); }
  @keyframes side { from { transform: translateX(40px); opacity: 0; } }
  @keyframes up { from { transform: translateY(100%); } }
  :global(.lm.mac) .head { display: flex; align-items: center; gap: 12px; justify-content: space-between; padding: 16px 16px 12px 24px; }
  :global(.lm.mac) .body { flex: 1; overflow-y: auto; padding: 0 24px 24px; }
  :global(.lm.phone) .sheet { left: 0; right: 0; bottom: 0; max-height: calc(100% - 24px); border-radius: 28px 28px 0 0; animation: up var(--sheet); transition: transform var(--sheet); }
  :global(.lm.phone) .dragging { transition: none; }
  :global(.lm.phone) .head { touch-action: none; padding: 0 20px; }
  :global(.lm.phone) .head::before { content: ''; display: block; width: 32px; height: 4px; border-radius: 2px; background: var(--l4); margin: 0 auto; position: relative; top: 12px; }
  :global(.lm.phone) .head h2 { padding: 28px 0 8px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  :global(.lm.phone) .body { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding: 0 0 calc(16px + env(safe-area-inset-bottom)); }
</style>
