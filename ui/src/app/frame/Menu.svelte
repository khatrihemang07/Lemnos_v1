<!-- The drawn context menu for browsers. The Mac app shows the system's own instead. -->
<script lang="ts">
  import { tick } from 'svelte';
  import type { MenuItem } from '../lib/contract';
  import { useShell } from '../lib/shell.svelte';

  const shell = useShell();
  type Item = Exclude<MenuItem, '-'>;
  type Level = { items: MenuItem[]; x: number; y: number; i: number; box?: DOMRect };
  let levels = $state<Level[]>([]);
  let back: HTMLElement | null = null;
  let typed = '';
  let timer: ReturnType<typeof setTimeout>;
  let els: HTMLElement[] = $state([]);
  const real = (l: Level) => l.items.filter((x): x is Item => x !== '-');

  $effect(() => {
    const m = shell.menu;
    if (m) {
      back ??= document.activeElement as HTMLElement | null;
      levels = [{ items: m.items, x: m.x, y: m.y, i: 0 }];
      void tick().then(() => light(0, 0));
    } else if (levels.length) {
      levels = [];
      back?.focus?.({ preventScroll: true });
      back = null;
    }
  });

  const buttons = (level: number) => [...(els[level]?.querySelectorAll<HTMLButtonElement>('button') ?? [])];
  function light(level: number, i: number) {
    const l = levels[level];
    if (!l) return;
    l.i = i;
    buttons(level)[i]?.focus({ preventScroll: true });
  }
  async function sub(level: number, i: number, enter: boolean) {
    const item = real(levels[level]!)[i];
    levels.length = level + 1;
    if (!item?.sub || item.off) return;
    const r = buttons(level)[i]!.getBoundingClientRect();
    levels.push({ items: item.sub, x: r.right - 2, y: r.top - 5, i: -1, box: r });
    await tick();
    if (enter) light(level + 1, 0);
  }
  function pick(level: number, i: number) {
    const item = real(levels[level]!)[i];
    if (!item || item.off) return;
    if (item.sub) return void sub(level, i, true);
    shell.menu = null;
    item.run?.();
  }
  function hover(level: number, i: number) {
    if (levels[level]!.i === i && levels.length > level + 1) return;
    light(level, i);
    void sub(level, i, false);
  }
  /** Keeps a menu inside the window. */
  function fit(el: HTMLElement, l: Level) {
    const r = el.getBoundingClientRect();
    let left = l.x;
    let top = l.y;
    if (left + r.width > innerWidth - 8) left = l.box ? l.box.left - r.width + 4 : Math.max(8, l.x - r.width);
    if (top + r.height > innerHeight - 8) top = Math.max(8, innerHeight - r.height - 8);
    el.style.left = `${left}px`;
    el.style.top = `${top}px`;
  }
  function keys(e: KeyboardEvent) {
    if (!levels.length) return;
    const L = levels.length - 1;
    const l = levels[L]!;
    const n = real(l).length;
    const k = e.key;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (k === 'Escape') shell.menu = null;
    else if (k === 'ArrowDown') light(L, (l.i + 1) % n);
    else if (k === 'ArrowUp') light(L, (l.i - 1 + n) % n);
    else if (k === 'ArrowRight') void sub(L, l.i, true);
    else if (k === 'ArrowLeft' && L) {
      levels.length = L;
      light(L - 1, levels[L - 1]!.i);
    } else if (k === 'Enter' || k === ' ') pick(L, l.i);
    else if (k.length === 1) {
      typed += k.toLowerCase();
      clearTimeout(timer);
      timer = setTimeout(() => (typed = ''), 600);
      const i = real(l).findIndex((x) => x.label.toLowerCase().startsWith(typed));
      if (i >= 0) light(L, i);
    }
  }
  function outside(e: PointerEvent) {
    if (levels.length && !(e.target as Element).closest('.mn')) shell.menu = null;
  }
  const close = () => {
    if (shell.menu) shell.menu = null;
  };
</script>

<svelte:window onkeydowncapture={keys} onpointerdowncapture={outside} onblur={close} onresize={close} />

{#each levels as l, level (level)}
  <div class="mn" role="menu" tabindex="-1" bind:this={els[level]} use:fit={l} oncontextmenu={(e) => e.preventDefault()}>
    {#each l.items as item, j (j)}
      {#if item === '-'}
        <hr />
      {:else}
        {@const i = real(l).indexOf(item)}
        <button
          type="button"
          role={item.check === undefined ? 'menuitem' : 'menuitemcheckbox'}
          aria-checked={item.check}
          tabindex="-1"
          class:h={l.i === i}
          class:d={item.danger}
          aria-disabled={item.off || undefined}
          aria-haspopup={item.sub ? 'menu' : undefined}
          data-c={item.check ? '✓' : ''}
          onpointermove={() => hover(level, i)}
          onclick={() => pick(level, i)}
        ><b>{item.label}</b><small>{item.sub ? '›' : (item.key ?? '')}</small></button>
      {/if}
    {/each}
  </div>
{/each}

<style>
  .mn { position: fixed; z-index: 1000; min-width: 214px; max-width: 320px; max-height: calc(100vh - 16px); overflow-y: auto; padding: 5px; border-radius: 11px; background: var(--raised); color: var(--l1); box-shadow: var(--shadow), 0 0 0 1px var(--edge); font: 14px/1.3 var(--font); user-select: none; animation: mn 90ms ease-out; }
  @keyframes mn { from { opacity: 0; } }
  button { display: flex; align-items: center; gap: 8px; width: 100%; height: 30px; padding: 0 10px 0 6px; border-radius: 7px; text-align: left; }
  button:focus-visible { outline: 0; }
  button::before { content: attr(data-c); width: 14px; font-size: 12px; flex: none; }
  b { font-weight: 400; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { font-size: 13px; color: var(--l3); margin-left: 18px; }
  @media (pointer: coarse) { button { height: 44px; font-size: 16px; } }
  .h { background: var(--lamp); color: var(--lamp-ink); }
  .h small { color: inherit; }
  [aria-disabled='true'] { color: var(--l4); opacity: .65; }
  .d:not(.h) { color: var(--need); }
  hr { border: 0; height: 1px; margin: 5px 10px; background: var(--edge); }
</style>
