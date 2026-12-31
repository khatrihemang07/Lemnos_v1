<!-- A drawer from the right on the Mac, a bottom sheet on the phone, as the prototype's frame has. -->
<script lang="ts">
  import { overlay } from '../lib/overlay';
  import { onMount, type Snippet } from 'svelte';

  let {
    title,
    phone,
    onclose,
    children,
  }: { title: string; phone: boolean; onclose: () => void; children: Snippet } = $props();
  let box = $state<HTMLDivElement>();
  let drag = $state(0);
  let from: number | null = null;

  onMount(() => {
    const back = document.activeElement as HTMLElement | null;
    box?.querySelector<HTMLElement>('[data-x]')?.focus({ preventScroll: true });
    if (phone) box?.focus({ preventScroll: true });
    return () => {
      if (back?.isConnected) back.focus({ preventScroll: true });
    };
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      return onclose();
    }
    if (e.key !== 'Tab' || !box) return;
    // Focus stays inside while it is open.
    const all = [...box.querySelectorAll<HTMLElement>('button:not(:disabled),input:not(:disabled),a[href]')];
    const first = all[0];
    const last = all.at(-1);
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last?.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first?.focus();
    }
  }
  function end() {
    if (from === null) return;
    from = null;
    if (box && drag > box.offsetHeight / 3) onclose();
    drag = 0;
  }
</script>

<div use:overlay class="scrim" class:phone role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="sheet" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" bind:this={box} style:transform={drag ? `translateY(${drag}px)` : null} {onkeydown}>
    {#if phone}
      <div
        class="grab"
        role="presentation"
        onpointerdown={(e) => { from = e.clientY; e.currentTarget.setPointerCapture?.(e.pointerId); }}
        onpointermove={(e) => { if (from !== null) drag = Math.max(0, e.clientY - from); }}
        onpointerup={end}
        onpointercancel={end}
      ><h3>{title}</h3></div>
    {:else}
      <div class="shead">
        <h2>{title}</h2>
        <button class="btn" data-x onclick={onclose}>
          <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>Close <span class="k">Esc</span>
        </button>
      </div>
    {/if}
    <div class="sbody">{@render children()}</div>
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 10; }
  .sheet { position: absolute; right: 0; top: 0; bottom: 0; width: 420px; max-width: 100%; background: var(--plane); box-shadow: var(--shadow); display: flex; flex-direction: column; animation: side var(--sheet); }
  .shead { display: flex; align-items: center; gap: 12px; justify-content: space-between; padding: 16px 16px 12px 24px; }
  .shead h2 { font-size: 20px; line-height: 28px; }
  .sbody { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding: 0 24px 24px; }
  .phone .sheet { left: 0; top: auto; width: auto; max-height: calc(100% - 24px); border-radius: 28px 28px 0 0; animation: up var(--sheet); }
  .grab { touch-action: none; padding: 0 20px; }
  .grab::before { content: ''; display: block; width: 32px; height: 4px; border-radius: 2px; background: var(--l4); margin: 0 auto; position: relative; top: 12px; }
  .grab h3 { font-size: 20px; font-weight: 600; color: var(--l1); padding: 28px 0 8px; }
  .phone .sbody { padding: 0 20px calc(16px + var(--safe-bottom) + var(--toast, 0px)); }
  @keyframes side { from { transform: translateX(40px); opacity: 0; } }
  @keyframes up { from { transform: translateY(100%); } }
</style>
