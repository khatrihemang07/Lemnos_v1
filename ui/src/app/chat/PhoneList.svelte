<script lang="ts">
  import Icon from '../frame/Icon.svelte';
  import PhoneScreen from '../home/PhoneScreen.svelte';
  import Row from '../home/Row.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { clock, groups } from '../lib/words';

  const shell = useShell();
  const g = $derived(groups(shell.store.rows));
  const lists = $derived([g.needs, g.working, g.rest].filter((l) => l.length));
</script>

<PhoneScreen bar="Chat">
  {#snippet title()}Chat{/snippet}
  {#snippet tools()}
    <button class="icon" aria-label="New chat" disabled={shell.away} onclick={() => shell.fresh()}><Icon name="plus" /></button>
  {/snippet}
  {#if shell.away}
    <div class="note">Can't reach your Mac. You can read, but not send.{#if shell.store.device.savedAt}{' '}Saved {clock(shell.store.device.savedAt)}.{/if}</div>
  {/if}
  {#if shell.store.error}
    <div class="note" role="alert">{shell.store.error} <button class="btn" onclick={() => shell.store.refresh()}>Try again</button></div>
  {/if}
  {#each lists as list, i (list[0]!.id)}
    {#each list as c, j (c.id)}<Row chat={c} gap={i > 0 && j === 0} />{/each}
  {:else}
    {#if shell.store.loaded && !shell.store.error}<p class="empty">No chats yet.</p>{/if}
  {/each}
  {#if shell.store.archived.length}
    <div class="arch"><button class="btn" aria-expanded={shell.archive} onclick={() => (shell.archive = !shell.archive)}>Archived ({shell.store.archived.length})</button></div>
    {#if shell.archive}{#each shell.store.archived as c (c.id)}<Row chat={c} />{/each}{/if}
  {/if}
</PhoneScreen>

<style>
  .note { margin: 0 20px 16px; padding: 12px 16px; border-radius: var(--r2); background: var(--need-soft); color: var(--l1); }
  .empty { padding: 0 20px; color: var(--l3); font-size: 16px; }
  .arch { padding: 16px 20px; }
</style>
