<!-- The Mac does not answer, or has not yet: what is shown, how old it is, and Try again. -->
<script lang="ts">
  import { keeps } from '../lib/contract';
  import { useShell } from '../lib/shell.svelte';
  import { clock } from '../lib/words';

  const shell = useShell();
  const device = $derived(shell.store.device);
  const saved = $derived(device.savedAt ? ` ${keeps(device) ? 'Saved' : 'Last read'} ${clock(device.savedAt)}.` : '');
</script>

{#if shell.away}
  <div class="note" role="status">
    <span>
      {#if device.checking}<b>Checking with your Mac.</b> Changes are off until it answers.{saved}
      {:else if device.companion}<b>Your Mac is not answering.</b> You can read what is here. Sending and stopping come back when it does.{saved}
      {:else}<b>Could not reach the engine.</b> Showing what was last known. Changes are off.{saved}{/if}
    </span>
    {#if !device.checking && shell.prefs.retry}
      <button class="btn" onclick={() => { shell.say(device.companion ? 'Trying your Mac.' : 'Trying again.'); void shell.prefs.retry?.(); }}>Try again</button>
    {/if}
  </div>
{/if}

<style>
  .note { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; background: var(--need-soft); color: var(--l1); border-radius: var(--r2); padding: 10px 16px; margin-bottom: 12px; }
  b { font-weight: 600; }
  :global(.lm.phone) .note { margin: 0 var(--m) 16px; padding: 12px 16px; }
</style>
