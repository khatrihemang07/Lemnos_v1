<!-- The drawn menu, used where there is no system menu (`client.contextMenu`). -->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { MenuItem } from '../lib/contract';

  let {
    items,
    x,
    y,
    onclose,
    keyboard = false,
  }: { items: MenuItem[]; x: number; y: number; onclose: () => void; keyboard?: boolean } = $props();
  let el = $state<HTMLDivElement>();
  let at = $state({ left: 0, top: 0 });
  let typed = '';
  let timer = 0;

  const buttons = () => [...(el?.querySelectorAll<HTMLButtonElement>('button') ?? [])];
  const light = (i: number) => {
    const all = buttons();
    all[(i + all.length) % all.length]?.focus({ preventScroll: true });
  };

  onMount(() => {
    const back = document.activeElement as HTMLElement | null;
    void tick().then(() => {
      const r = el!.getBoundingClientRect();
      at = {
        left: x + r.width > innerWidth - 8 ? Math.max(8, x - r.width) : x,
        top: y + r.height > innerHeight - 8 ? Math.max(8, innerHeight - r.height - 8) : y,
      };
      if (keyboard) light(0);
      else el?.focus({ preventScroll: true });
    });
    return () => {
      if (back?.isConnected) back.focus({ preventScroll: true });
    };
  });

  function onkeydown(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    const all = buttons();
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'Escape' || e.key === 'Tab') onclose();
    else if (e.key === 'ArrowDown') light(i + 1);
    else if (e.key === 'ArrowUp') light(i < 0 ? -1 : i - 1);
    else if (e.key === 'Home') light(0);
    else if (e.key === 'End') light(-1);
    else if (e.key === 'Enter' || e.key === ' ') all[i]?.click();
    else if (e.key.length === 1) {
      typed += e.key.toLowerCase();
      clearTimeout(timer);
      timer = window.setTimeout(() => (typed = ''), 600);
      all.find((b) => b.querySelector('b')?.textContent?.toLowerCase().startsWith(typed))?.focus();
    }
  }
  function pick(item: Exclude<MenuItem, '-'>) {
    if (item.off) return;
    onclose();
    item.run?.();
  }
</script>

<svelte:window
  onpointerdown={(e) => !el?.contains(e.target as Node) && onclose()}
  onresize={onclose}
  onblur={onclose}
/>

<div class="mn" role="menu" tabindex="-1" bind:this={el} style:left="{at.left}px" style:top="{at.top}px" {onkeydown} oncontextmenu={(e) => e.preventDefault()}>
  {#each items as item}
    {#if item === '-'}
      <hr />
    {:else}
      <button type="button" role={item.check === undefined ? 'menuitem' : 'menuitemradio'} aria-checked={item.check} aria-disabled={item.off || undefined} class:d={item.danger} tabindex="-1" onclick={() => pick(item)} onpointermove={(e) => e.currentTarget.focus({ preventScroll: true })}>
        <span aria-hidden="true">{item.check ? '✓' : ''}</span><b>{item.label}</b><small>{item.key ?? ''}</small>
      </button>
    {/if}
  {/each}
</div>

<style>
  .mn { position: fixed; z-index: 1000; min-width: 214px; max-width: 320px; padding: 5px; border-radius: 11px; background: var(--raised); color: var(--l1); box-shadow: var(--shadow), 0 0 0 1px var(--edge); font: 14px/1.3 var(--font); user-select: none; animation: mn 90ms ease-out; }
  @keyframes mn { from { opacity: 0; } }
  button { display: flex; align-items: center; gap: 8px; width: 100%; height: 30px; padding: 0 10px 0 6px; border-radius: 7px; text-align: left; }
  button span { width: 14px; font-size: 12px; flex: none; }
  b { font-weight: 400; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { font-size: 13px; color: var(--l3); margin-left: 18px; }
  button:focus { outline: 0; background: var(--lamp); color: var(--lamp-ink); }
  button:focus small { color: inherit; }
  button[aria-disabled] { color: var(--l4); opacity: .65; }
  .d:not(:focus) { color: var(--need); }
  hr { border: 0; height: 1px; margin: 5px 10px; background: var(--edge); }
  @media (pointer: coarse) { button { height: 48px; font-size: 16px; } }
</style>
