<!-- A first message not yet confirmed has no chat to show it in: Home says it is there. -->
<script lang="ts">
  import { useShell } from '../lib/shell.svelte';
  const shell = useShell();
  const list = $derived(shell.store.outbox.list.filter((e) => e.name === 'send' && !e.input.chat));
</script>

{#each list as e (e.request)}
  <button class="new" onclick={() => shell.fresh()}>
    <b>{e.input.text}</b><span>{e.state === 'waiting' ? 'Waiting for the one before' : e.state === 'sending' && !shell.away ? 'Sending' : 'Not confirmed yet'}</span>
  </button>
{/each}

<style>
  .new { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 4px 16px; width: 100%; padding: 12px 0; text-align: left; }
  b { font-weight: 500; font-size: 16px; color: var(--l1); overflow: hidden; white-space: nowrap; text-overflow: ellipsis; max-width: 100%; }
  span { font-size: 14px; color: var(--l3); }
  :global(.lm.phone) .new { padding: 12px var(--m); min-height: 72px; flex-direction: column; justify-content: center; }
</style>
