<!-- Profile and model, beside the box that asked. Typing stays in the box and narrows it. -->
<script lang="ts">
  import { named } from '../lib/models';
  import { placeList } from './place';
  import { useShell } from '../lib/shell.svelte';
  import { COLOR } from '../lib/words';

  const shell = useShell();
  const where = $derived(shell.picker?.where ?? 'home');
  const key = $derived(where === 'home' ? 'home' : (shell.openId ?? 'new'));
  const now = $derived(shell.who(where));
  let typed = $state('');
  const list = $derived(
    shell.store.profiles
      .flatMap((p) => named(p.models).map((m) => ({ p, model: m.id, label: m.name, full: m.full })))
      .filter((x) => (x.p.name + (x.model || x.label)).toLowerCase().replace(/\s/g, '').includes(typed)),
  );
  let r = $state(0);
  let el = $state<HTMLDivElement>();
  let style = $state('');

  $effect(() => {
    if (!shell.picker) {
      typed = '';
      r = -1;
    } else if (r < 0) r = Math.max(0, list.findIndex((x) => x.p.id === now.id && x.model === now.model));
  });
  $effect(() => {
    const p = shell.picker;
    if (!p || !el) return;
    void list;
    el.style.maxHeight = '';
    const { top, height } = placeList(p.anchor, el.scrollHeight, innerHeight);
    style = `left: ${p.anchor.left}px; top: ${top}px; max-height: ${height}px`;
    el.querySelector('[aria-selected=true]')?.scrollIntoView?.({ block: 'nearest' });
  });

  function choose(i: number) {
    const x = list[i];
    if (!x) return;
    shell.choose(key, x.p.id, x.model);
    const box = where === 'home' ? '[data-find]' : 'textarea[aria-label=Message]';
    shell.picker = null;
    document.querySelector<HTMLElement>(box)?.focus();
  }
  function keys(e: KeyboardEvent) {
    if (!shell.picker) return;
    const eat = () => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      eat();
      r = (r + (e.key === 'ArrowDown' ? 1 : -1) + list.length) % (list.length || 1);
    } else if (e.key === 'Enter') {
      eat();
      choose(r);
    } else if (e.key === 'Escape') {
      eat();
      shell.picker = null;
    } else if (e.key === 'Tab') shell.picker = null;
    else if (e.key === 'Backspace' && typed) {
      eat();
      typed = typed.slice(0, -1);
      r = 0;
    } else if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
      eat();
      typed += e.key === ' ' ? '' : e.key.toLowerCase();
      r = 0;
    }
  }
  function outside(e: PointerEvent) {
    if (shell.picker && !(e.target as Element).closest('.picker, [data-who]')) shell.picker = null;
  }
</script>

<svelte:window onkeydowncapture={keys} onpointerdowncapture={outside} />

{#if shell.picker}
  <div class="picker" role="listbox" aria-label="Choose profile and model" bind:this={el} {style}>
    {#each list as x, i (x.p.id + x.model)}
      <button class="pick" role="option" aria-selected={i === r} onclick={() => choose(i)}>
        <i class="ai-dot" style="background: {COLOR[x.p.harness]}"></i><b>{x.p.name}</b><small title={x.model}>{x.label}{#if x.full}<em>{x.full}</em>{/if}</small>
      </button>
    {:else}
      <p class="pick">No AI matches</p>
    {/each}
  </div>
{/if}

<style>
  .picker { position: fixed; z-index: 11; width: 420px; max-width: calc(100vw - 16px); max-height: 60vh; overflow-y: auto; background: var(--raised); border-radius: var(--r2); box-shadow: var(--shadow), 0 0 0 1px var(--edge); padding: 6px; }
  .pick { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 36px; flex: none; padding: 0 12px; border-radius: 9px; color: var(--l2); white-space: nowrap; }
  .picker .ai-dot { margin: 0; }
  b { font-weight: 600; color: var(--l1); }
  b { flex: none; }
  small { margin-left: auto; font-size: 13px; color: var(--l3); overflow: hidden; text-overflow: ellipsis; text-align: right; }
  em { display: block; font-style: normal; color: var(--l4); line-height: 14px; overflow: hidden; text-overflow: ellipsis; }
  .pick[aria-selected='true'] { background: var(--lamp-soft); }
</style>
