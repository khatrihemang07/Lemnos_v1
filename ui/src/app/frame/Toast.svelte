<script lang="ts">
  import { useShell } from '../lib/shell.svelte';
  const shell = useShell();
</script>

<div class="toast" role="status" hidden={!shell.toast}>
  <span>{shell.toast?.text}</span>
  {#if shell.toast?.undo}
    <button class={shell.phone ? 'undo' : 'btn'} onclick={() => { const u = shell.toast?.undo; shell.toast = null; u?.(); }}>Undo</button>
  {/if}
</div>

<style>
  :global(.lm.mac) .toast { position: fixed; right: 24px; top: 16px; z-index: 12; display: flex; gap: 12px; align-items: center; max-width: min(420px, 90vw); background: var(--raised); color: var(--l1); border-radius: var(--r2); box-shadow: var(--shadow), 0 0 0 1px var(--edge); padding: 10px 16px; font-size: 14px; }
  :global(.lm.phone) .toast { position: fixed; left: 20px; right: 20px; bottom: calc(88px + env(safe-area-inset-bottom)); z-index: 25; display: flex; align-items: center; gap: 8px; min-height: 48px; padding: 0 4px 0 16px; border-radius: var(--r2); background: var(--l1); color: var(--ground); font-size: 14px; box-shadow: 0 6px 20px #0006; }
  :global(.lm.phone.inchat) .toast { bottom: 150px; }
  .toast span { flex: 1; padding: 0; }
  :global(.lm.phone) .toast span { padding: 12px 0; }
  .undo { height: 48px; padding: 0 16px; font-weight: 700; color: inherit; text-decoration: underline; text-underline-offset: 4px; }
</style>
