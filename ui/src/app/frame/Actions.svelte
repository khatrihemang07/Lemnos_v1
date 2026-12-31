<!-- The phone's form of a context menu: the same items in a sheet, one level at a time. -->
<script lang="ts">
  import type { MenuItem } from '../lib/contract';
  import { useShell } from '../lib/shell.svelte';
  import Icon from './Icon.svelte';
  import Sheet from './Sheet.svelte';

  const shell = useShell();
  type Item = Exclude<MenuItem, '-'>;
  let path = $state<Item[]>([]);
  const items = $derived(
    (path.at(-1)?.sub ?? shell.menu?.items ?? []).filter((x): x is Item => x !== '-'),
  );
  /** A list too long to look through is narrowed by typing. */
  const LONG = 8;
  let typed = $state('');
  const shown = $derived(
    typed ? items.filter((i) => i.label.toLowerCase().replace(/[\s_-]/g, '').includes(typed.toLowerCase().replace(/[\s_-]/g, ''))) : items,
  );
  $effect(() => {
    if (!shell.menu) path = [];
  });
  // A new level starts unfiltered.
  $effect(() => {
    void [shell.menu, path.length];
    typed = '';
  });
  function pick(item: Item) {
    if (item.off) return;
    if (item.sub) path.push(item);
    else {
      shell.menu = null;
      item.run?.();
    }
  }
</script>

{#if shell.menu}
  <Sheet title={path.at(-1)?.label ?? shell.menu.title} onclose={() => (shell.menu = null)}>
    {#if path.length}
      <button class="act" onclick={() => path.pop()}><Icon name="back" />Back</button>
    {/if}
    {#if items.length > LONG}
      <input type="search" class="find" bind:value={typed} placeholder="Find" aria-label="Find" autocomplete="off" spellcheck="false" />
    {/if}
    {#each shown as item (item.label)}
      <button class="act" class:danger={item.danger} disabled={item.off} aria-pressed={item.check} onclick={() => pick(item)}>
        <span class="mark">{#if item.check}<Icon name="check" />{/if}</span>
        <span>{item.label}</span>
        {#if item.sub}<span class="more">›</span>{/if}
      </button>
    {/each}
  </Sheet>
{/if}

<style>
  .find { display: block; width: calc(100% - 40px); height: 48px; margin: 0 20px 8px; padding: 0 16px; border-radius: var(--r2); background: var(--ground); box-shadow: inset 0 0 0 1px var(--edge); color: var(--l1); font-size: 16px; }
  .act { display: flex; align-items: center; gap: 16px; width: 100%; min-height: 56px; padding: 0 20px; font-size: 16px; color: var(--l1); }
  .act span:nth-child(2) { flex: 1; overflow-wrap: anywhere; }
  .mark { width: 24px; flex: none; }
  .more { color: var(--l3); }
  .danger { color: var(--need); }
</style>
