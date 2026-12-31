<script lang="ts">
  import { type Place, useShell } from '../lib/shell.svelte';
  import { groups, needing } from '../lib/words';
  import Icon from './Icon.svelte';

  let { places }: { places: [Place, string, number][] } = $props();
  const shell = useShell();
  const needs = $derived(groups(shell.store.rows).needs);
  const at = $derived(places.findIndex((p) => p[0] === shell.place));
  const stuck = $derived(needs.some((r) => r.state !== 'idle'));
</script>

<nav aria-label="Places" style="grid-template-columns: repeat({places.length}, 1fr)">
  {#if at >= 0}<i class="glide" style="left: calc({((at + 0.5) / places.length) * 100}% - 28px)"></i>{/if}
  {#each places as [id, title] (id)}
    <button class:cur={shell.place === id} aria-current={shell.place === id ? 'page' : undefined} aria-label={id === 'chat' ? needing(title, needs.length) : title} onclick={() => shell.go(id)}>
      <span class="pill"><Icon name={id} /></span>{title}
      {#if id === 'chat' && needs.length}<span class="badge" class:good={!stuck} aria-hidden="true">{needs.length}</span>{/if}
    </button>
  {/each}
</nav>

<style>
  nav { position: absolute; left: 0; right: 0; bottom: 0; height: calc(80px + var(--safe-bottom)); padding-bottom: var(--safe-bottom); display: grid; background: var(--plane); }
  button { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; font-size: 13px; color: var(--l3); position: relative; text-align: center; }
  .cur { color: var(--l1); font-weight: 600; }
  .pill { width: 56px; height: 32px; border-radius: 16px; display: grid; place-items: center; position: relative; z-index: 1; }
  .glide { position: absolute; top: 14px; width: 56px; height: 32px; border-radius: 16px; background: var(--lit); box-shadow: inset 0 0 0 1px var(--edge); transition: left var(--glide); pointer-events: none; }
  .badge { position: absolute; top: 12px; left: calc(50% + 6px); z-index: 2; min-width: 18px; height: 18px; border-radius: 9px; background: var(--need); color: var(--ground); font: 600 13px/18px var(--font); text-align: center; padding: 0 5px; }
  .badge.good { background: var(--good); }
</style>
