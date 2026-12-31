<script lang="ts">
  import { tick } from 'svelte';
  import { useShell } from '../lib/shell.svelte';
  const shell = useShell();
  let el = $state<HTMLDivElement>();
  // A phone has no empty place for it, so what reaches the bottom ends above it meanwhile.
  $effect(() => {
    const app = el?.closest<HTMLElement>('.lm.phone');
    if (!app) return;
    if (shell.toast) void tick().then(() => app.style.setProperty('--toast', `${el!.offsetHeight + 8}px`));
    else app.style.removeProperty('--toast');
  });
</script>

<div class="toast" role="status" hidden={!shell.toast} bind:this={el}>
  <span>{shell.toast?.text}</span>
  {#if shell.toast?.undo}
    <button class={shell.phone ? 'undo' : 'btn'} onclick={() => { const u = shell.toast?.undo; shell.toast = null; u?.(); }}>Undo</button>
  {/if}
</div>

<style>
  /* The Mac: beside the dock in its own row, where nothing else is. */
  :global(.lm.mac) .toast { position: fixed; right: 24px; bottom: calc(12px + var(--safe-bottom)); z-index: 12; display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: center; max-width: min(420px, calc(50vw - 200px)); background: var(--raised); color: var(--l1); border-radius: var(--r2); box-shadow: var(--shadow), 0 0 0 1px var(--edge); padding: 8px 12px; font-size: 13px; line-height: 18px; }
  :global(.lm.mac.rail) .toast { right: auto; left: 10px; width: 148px; max-width: calc(100vw - 20px); bottom: 16px; }
  :global(.lm.phone) .toast { position: fixed; left: 20px; right: 20px; bottom: calc(84px + var(--safe-bottom)); z-index: 25; display: flex; align-items: center; gap: 8px; min-height: 48px; padding: 0 4px 0 16px; border-radius: var(--r2); background: var(--l1); color: var(--ground); font-size: 14px; box-shadow: var(--shadow); }
  /* A chat, a new one and a sheet have no bar of places under them. */
  :global(.lm.phone:has(.page, .sheet)) .toast { bottom: calc(4px + var(--safe-bottom)); }
  .toast span { flex: 1; padding: 0; }
  :global(.lm.phone) .toast span { padding: 12px 0; }
  .undo { height: 48px; padding: 0 16px; font-weight: 700; color: inherit; text-decoration: underline; text-underline-offset: 4px; }
</style>
