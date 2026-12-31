<!-- No AI is set up, so nothing can be asked: say so, with the way to add one. -->
<script lang="ts">
  import { useShell } from '../lib/shell.svelte';
  const shell = useShell();
</script>

{#if shell.store.profilesRead && !shell.store.profiles.length && !shell.away}
  <div class="note" role="status">
    <span><b>No AI is set up yet.</b> Lemnos finds Claude, Codex and Command Code on your Mac. Add a profile to start a chat.</span>
    <button class="btn main" onclick={() => shell.go('settings', 'ai')}>Add a profile</button>
  </div>
{/if}

<style>
  .note { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; background: var(--plane); color: var(--l1); border-radius: var(--r2); padding: 12px 16px; margin-bottom: 12px; }
  b { font-weight: 600; }
  :global(.lm.phone) .note { margin: 0 var(--m) 16px; }
</style>
