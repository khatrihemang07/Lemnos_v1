<script lang="ts">
  import { useShell } from '../lib/shell.svelte';
  import { clock, groups, headline } from '../lib/words';
  import PhoneScreen from './PhoneScreen.svelte';
  import Row from './Row.svelte';

  const shell = useShell();
  const who = $derived(shell.who('home'));
  const g = $derived(groups(shell.store.rows));
  const lists = $derived([g.needs, g.working, g.rest].filter((l) => l.length));
  const head = $derived(headline(shell.store.rows, shell.away, true));
  const quiet = $derived(!shell.store.loaded || shell.store.error);
</script>

<PhoneScreen bar={quiet ? 'Home' : `${head.lead} ${head.need}`}>
  {#snippet title()}
    <span role="status">{#if quiet}Home{:else}{head.lead}{#if head.need}{' '}<span style="color: var(--need)">{head.need}</span>{/if}{/if}</span>
  {/snippet}
  {#if shell.store.error}
    <div class="note" role="alert">{shell.store.error}<button class="btn" onclick={() => shell.store.refresh()}>Try again</button></div>
  {/if}
  {#if shell.away}
    <div class="note">You can read what is here. Sending and stopping come back when your Mac does.{#if shell.store.device.savedAt}{' '}Saved {clock(shell.store.device.savedAt)}.{/if}</div>
  {/if}
  <div class="askline">
    <button class="line" disabled={shell.away} onclick={() => shell.fresh()}>Find or ask anything</button>
    <button class="who" data-who="home" onclick={(e) => shell.pickProfile('home', e.currentTarget)}><span>{who.name}</span><span>{who.model}</span></button>
  </div>
  {#each lists as list, i (list[0]!.id)}
    {#each list as c, j (c.id)}<Row chat={c} gap={i > 0 && j === 0} />{/each}
  {:else}
    {#if !quiet}<p class="empty">Nothing here yet.</p>{/if}
  {/each}
</PhoneScreen>

<style>
  .askline { display: flex; align-items: flex-end; gap: 12px; margin: 0 20px 24px; }
  .line { flex: 1; min-height: 48px; font-size: 20px; color: var(--l3); border-bottom: 1px solid var(--edge); text-align: left; white-space: nowrap; overflow: hidden; }
  .who { min-height: 48px; max-width: 45%; display: flex; flex-direction: column; align-items: flex-end; justify-content: center; font-size: 13px; line-height: 18px; color: var(--l3); flex: none; }
  .who span { max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .note { margin: 0 20px 16px; padding: 12px 16px; border-radius: var(--r2); background: var(--need-soft); color: var(--l1); display: grid; gap: 8px; justify-items: start; }
  .empty { padding: 0 20px; color: var(--l3); font-size: 16px; }
</style>
