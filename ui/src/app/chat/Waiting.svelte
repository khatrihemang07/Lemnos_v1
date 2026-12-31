<!-- What was sent and is not yet confirmed: the words as yours, and how it stands. -->
<script lang="ts">
  import { useShell } from '../lib/shell.svelte';
  import type { Message } from '../lib/contract';

  let { chat, messages = [] }: { chat?: string; messages?: Message[] } = $props();
  const shell = useShell();
  const list = $derived.by(() => {
    // The Mac's own message may arrive before the answer to the send does. Each stands for one
    // of what was sent, and none for one that has not been asked yet.
    const theirs = messages.filter((m) => m.from === 'user');
    return [...shell.store.outbox.sent, ...shell.store.outbox.list].filter((e) => {
      if (e.input.chat !== chat) return false;
      if (e.state === 'waiting') return true;
      const at = theirs.findIndex((m) => m.text === e.input.text && m.at >= e.at - 5000);
      if (at < 0) return true;
      theirs.splice(at, 1);
      return false;
    });
  });
  const ACT = { send: '', carryOn: 'Carry on: ', giveTo: 'Give to another AI: ' };
</script>

{#each list as e (e.request)}
  <div class="pending">
    {#if e.input.text}<div class="you">{e.input.text}</div>{/if}
    <p role="status">{ACT[e.name]}{e.state === 'waiting' ? 'Waiting for the one before' : e.state === 'sent' ? 'Sent' : e.state === 'sending' && !shell.away ? 'Sending' : 'Not confirmed yet'}</p>
  </div>
{/each}

<style>
  .pending { display: flex; flex-direction: column; align-items: flex-end; gap: 8px; }
  .you { max-width: min(80%, 70ch); background: var(--lit); color: var(--l1); border-radius: var(--r3); padding: 8px 16px; white-space: pre-wrap; overflow-wrap: anywhere; font-size: var(--read); }
  p { font-size: 13px; color: var(--l3); }
  :global(.lm.phone) .pending { margin: 16px 0; }
</style>
