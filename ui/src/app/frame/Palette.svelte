<!-- Cmd+K: search or jump. -->
<script lang="ts">
  import { overlay } from '../lib/overlay';
  import { find } from '../lib/commands';
  import { type Place, useShell } from '../lib/shell.svelte';
  import { commands } from './commands';

  let { places }: { places: [Place, string, number][] } = $props();
  const shell = useShell();
  let q = $state('');
  let i = $state(0);
  const list = $derived(shell.palette ? find(commands(shell, places), q) : []);
  let box = $state<HTMLInputElement>();
  let plist = $state<HTMLDivElement>();
  let back: HTMLElement | null = null;
  $effect(() => {
    if (shell.palette && box) {
      back = document.activeElement as HTMLElement | null;
      q = '';
      i = 0;
      box.focus();
      return () => back?.isConnected && back.focus?.({ preventScroll: true });
    }
  });
  $effect(() => {
    void [i, list];
    plist?.querySelector('[aria-selected=true]')?.scrollIntoView?.({ block: 'nearest' });
  });
  function pick(n: number) {
    const c = list[n];
    shell.palette = false;
    if (c) queueMicrotask(c.run);
  }
  function keys(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      i = Math.max(0, Math.min(list.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      pick(i);
    } else if (e.key === 'Tab') e.preventDefault();
  }
</script>

{#if shell.palette}
  <div use:overlay class="scrim" role="dialog" aria-label="Search or jump" tabindex="-1" onclick={(e) => e.target === e.currentTarget && (shell.palette = false)} onkeydown={() => {}}>
    <div class="pal">
      <input bind:this={box} bind:value={q} oninput={() => (i = 0)} onkeydown={keys} autocomplete="off" spellcheck="false" placeholder="Search or jump" aria-label="Search or jump" />
      <div class="plist" role="listbox" bind:this={plist}>
        {#each list as c, n (c.id)}
          <button class="cmd" role="option" aria-selected={n === i} onclick={() => pick(n)}>
            <span>{c.title}</span><span class="sub">{c.hint ?? c.group}</span>{#if c.key}<span class="k">{c.key}</span>{/if}
          </button>
        {:else}
          <p class="cmd">Nothing matches.</p>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 10; }
  .pal { width: 560px; max-width: calc(100% - 32px); margin: 96px auto 0; background: var(--raised); border-radius: var(--r3); box-shadow: var(--shadow); padding: 8px; display: flex; flex-direction: column; max-height: calc(100% - 160px); }
  input { font-size: 16px; padding: 10px 12px; border-bottom: 1px solid var(--edge); color: var(--l1); width: 100%; outline: 0; }
  .plist { overflow-y: auto; margin-top: 8px; }
  .cmd { display: flex; align-items: center; gap: 12px; width: 100%; height: 36px; padding: 0 12px; border-radius: var(--r1); white-space: nowrap; flex: none; }
  .cmd span:first-child { overflow: hidden; text-overflow: ellipsis; color: var(--l1); }
  .cmd .sub { margin-left: auto; }
  .cmd[aria-selected='true'] { background: var(--lamp-soft); }
  .cmd[aria-selected='true'] .k { display: inline-block; }
</style>
