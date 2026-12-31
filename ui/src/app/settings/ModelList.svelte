<!-- Many models: a find field, and one model a line. -->
<script lang="ts">
  import { matching, named } from '../lib/models';

  let { models, value, onpick }: { models: string[]; value: string; onpick: (id: string) => void } = $props();
  let typed = $state('');
  const shown = $derived(matching(named(models), typed));
  const scroll = (el: HTMLElement) => {
    if (el.getAttribute('aria-pressed') === 'true') el.scrollIntoView?.({ block: 'center' });
  };
</script>

<div class="ml">
  <input type="search" bind:value={typed} placeholder="Find a model" aria-label="Find a model" autocomplete="off" spellcheck="false" onkeydown={(e) => { if (e.key === 'Enter' && shown[0]) { e.preventDefault(); onpick(shown[0].id); } }} />
  {#each shown as m (m.id)}
    <button type="button" aria-pressed={m.id === value} onclick={() => onpick(m.id)} use:scroll>
      <span class="name">{m.name}</span>{#if m.full}<small>{m.full}</small>{/if}
    </button>
  {:else}
    <p>No model matches</p>
  {/each}
</div>

<style>
  .ml { display: flex; flex-direction: column; gap: 2px; }
  input { position: sticky; top: 0; z-index: 1; width: 100%; height: 40px; padding: 0 12px; margin-bottom: 8px; border-radius: var(--r2); background: var(--ground); box-shadow: inset 0 0 0 1px var(--edge); color: var(--l1); font-size: 16px; flex: none; }
  input:focus { box-shadow: inset 0 0 0 1px var(--lamp); }
  button { display: flex; flex-direction: column; justify-content: center; min-height: 40px; padding: 6px 12px; border-radius: var(--r1); color: var(--l1); flex: none; overflow-wrap: anywhere; }
  :global(.lm.phone) button { min-height: 48px; font-size: 16px; }
  @media (hover: hover) and (pointer: fine) { button:hover { background: var(--lamp-soft); } }
  button[aria-pressed='true'] { background: var(--lit); box-shadow: inset 3px 0 var(--lamp); font-weight: 600; }
  small { font-size: 13px; color: var(--l3); font-weight: 400; }
  p { padding: 8px 12px; color: var(--l3); }
</style>
