<!-- The floating dock, or the labelled rail by choice. -->
<script lang="ts">
  import { type Place, useShell } from '../lib/shell.svelte';
  import { groups, needing } from '../lib/words';
  import Icon from './Icon.svelte';

  let { places }: { places: [Place, string, number][] } = $props();
  const shell = useShell();
  const needs = $derived(groups(shell.store.rows).needs.length);
</script>

<nav class="dock" aria-label="Places">
  {#each places as [id, title, n] (id)}
    <button data-dock={id} aria-label={id === 'chat' ? needing(title, needs) : title} aria-current={shell.place === id ? 'page' : undefined} onclick={() => shell.go(id)}>
      <Icon name={id} /><span>{title}</span>
      {#if id === 'chat' && needs}<i class="need-dot" aria-hidden="true"></i>{/if}
      <kbd>{n}</kbd>
    </button>
  {/each}
</nav>

<style>
  .dock { grid-area: nav; justify-self: center; align-self: center; display: flex; gap: 4px; padding: 6px; border-radius: 15px; background: var(--raised); box-shadow: var(--shadow); z-index: 4; }
  button { position: relative; display: flex; align-items: center; justify-content: center; gap: 9px; height: 40px; min-width: 46px; padding: 0 12px; border-radius: 10px; color: var(--l3); font-size: 14px; font-weight: 500; }
  @media (hover: hover) and (pointer: fine) { button:hover { color: var(--l1); } }
  .dock button :global(svg.ic) { width: 21px; height: 21px; }
  button[aria-current='page'] { background: var(--lit); color: var(--l1); }
  span { display: none; }
  button[aria-current='page'] span { display: inline; }
  .need-dot { position: absolute; top: 5px; right: 6px; width: 8px; height: 8px; border-radius: 50%; background: var(--need); }
  kbd { display: none; position: absolute; bottom: -4px; right: -3px; font: 600 13px/18px var(--font); min-width: 18px; border-radius: 5px; text-align: center; background: var(--lamp); color: var(--lamp-ink); }
  :global(.opt) kbd { display: block; }
  :global(.rail) .dock { justify-self: stretch; align-self: stretch; flex-direction: column; padding: 16px 10px; border-radius: 0; background: var(--plane); box-shadow: none; }
  :global(.rail) button { justify-content: flex-start; }
  :global(.rail) span { display: inline; }
  :global(.rail) .need-dot { left: 28px; right: auto; }
</style>
