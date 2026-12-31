<!-- The Mac's chat list. -->
<script lang="ts">
  import { tick } from 'svelte';
  import type { ChatRow } from '../lib/contract';
  import Icon from '../frame/Icon.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { firstSentence, groups, needing, profileName, status } from '../lib/words';

  const shell = useShell();
  const g = $derived(groups(shell.store.rows));
  const sections = $derived(
    ([['Needs you', g.needs], ['Working', g.working], ['Earlier', g.rest]] as [string, ChatRow[]][]).filter((s) => s[1].length),
  );
  const second = (c: ChatRow): [string, string] => {
    if (c.state === 'working' && !shell.away) return [status(c).text, 'work'];
    if (c.state === 'limited') return [`${profileName(shell.store.profiles, c.profile, c.harness)} reached its limit`, 'need'];
    if (c.state !== 'idle') return [status(c, shell.away).text, status(c, shell.away).tone];
    if (c.unread) return ['New result, not read yet', ''];
    return [firstSentence(c.latest), ''];
  };
  let items = $state<HTMLDivElement>();
  let caret = $state<number | null>(null);
  const openAt = $derived([...sections.flatMap((s) => s[1])].findIndex((c) => c.id === shell.openId));
  // Opened from elsewhere, stepped to by key, or moved to another group.
  $effect(() => {
    void [shell.openId, openAt];
    void tick().then(() => items?.querySelector('[aria-current=true]')?.scrollIntoView?.({ block: 'nearest' }));
  });
  $effect(() => {
    void [shell.openId, shell.store.rows, shell.archive, shell.nolist];
    const sel = items?.querySelector<HTMLElement>('[aria-current=true]');
    caret = sel ? sel.offsetTop + 16 : null;
  });
</script>

{#snippet item(c: ChatRow)}
  <button class="item" data-chat={c.id} aria-current={c.id === shell.openId} onclick={() => shell.open(c.id)}>
    <b>{c.title}</b><span class={second(c)[1]}>{second(c)[0]}</span>
    {#if c.pinned}<i class="pin">Pinned</i>{/if}
  </button>
{/snippet}

<aside class="side">
  <div class="sidehead">
    <h1>Chats</h1>
    <button class="btn new" onclick={() => shell.fresh()}>New chat <span class="k">⌥T</span></button>
    <button class="btn toggle" aria-expanded={!shell.nolist} aria-label={shell.nolist ? needing('Show chats', g.needs.length) : 'Hide chats'} title="{shell.nolist ? 'Show' : 'Hide'} chats" onclick={() => shell.toggleList()}>
      <Icon name={shell.nolist ? 'side' : 'sideOn'} /><span class="k">⌘B</span>
      {#if shell.nolist && g.needs.length}<i class="need-dot" aria-hidden="true"></i>{/if}
    </button>
  </div>
  <div class="listbox" inert={shell.nolist}>
    <div class="items" bind:this={items}>
      {#if caret !== null}<i class="lcaret" style="top: {caret}px"></i>{/if}
      {#each sections as [title, rows] (title)}
        <h3>{title}</h3>
        {#each rows as c (c.id)}{@render item(c)}{/each}
      {:else}
        {#if shell.store.loaded}<p class="sub">No chats yet.</p>{/if}
      {/each}
      {#if shell.store.archived.length}
        <button class="btn quiet arch" aria-expanded={shell.archive} onclick={() => (shell.archive = !shell.archive)}>Archived ({shell.store.archived.length})</button>
        {#if shell.archive}{#each shell.store.archived as c (c.id)}{@render item(c)}{/each}{/if}
      {/if}
    </div>
  </div>
</aside>

<style>
  .side { width: var(--list); flex: none; display: flex; flex-direction: column; min-height: 0; }
  .sidehead { display: flex; align-items: center; gap: 8px; height: var(--line-h); margin: var(--top) 0 24px; }
  h1 { flex: 1; overflow: hidden; white-space: nowrap; }
  :global(.lm.mac) .sidehead .btn { position: relative; height: 36px; padding: 0 8px; }
  .need-dot { position: absolute; top: 4px; right: 4px; width: 8px; height: 8px; border-radius: 50%; background: var(--need); }
  .listbox { position: relative; flex: 1; min-height: 0; padding-bottom: var(--bottom); overflow-y: auto; overscroll-behavior: contain; scrollbar-gutter: stable both-edges; margin-inline: calc(-12px - var(--sb, 0px)); padding-inline: 12px; transition: opacity 180ms ease, transform 180ms ease, visibility 180ms; }
  :global(.nolist) .listbox { opacity: 0; transform: translateX(-16px); visibility: hidden; }
  /* Hidden, the list keeps no room but its button's: the conversation takes the rest. */
  .side { transition: width 180ms ease; }
  :global(.lm.mac.nolist) .side { width: 36px; margin-right: -20px; }
  :global(.nolist) .side h1, :global(.nolist) .side .new, :global(.nolist) .toggle .k { display: none; }
  :global(.lm.mac.nolist) .sidehead .toggle { width: 36px; justify-content: center; }
  :global(.nolist) .listbox { width: 0; overflow: hidden; margin: 0; padding: 0; }
  .items { position: relative; }
  h3 { font-size: 13px; line-height: 16px; font-weight: 600; color: var(--l3); padding: 24px 0 8px; }
  h3:first-of-type { padding-top: 0; }
  .item { scroll-margin-block: 8px var(--bottom); position: relative; display: block; width: calc(100% + 24px); height: 64px; margin: 0 -12px; padding: 12px; border-radius: var(--r1); z-index: 1; }
  @media (hover: hover) and (pointer: fine) { .item:hover { background: var(--plane); } }
  .item[aria-current='true'] { background: var(--lit); }
  .item b, .item span { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .item b { font-weight: 500; color: var(--l1); font-size: 16px; line-height: 20px; }
  .item span { font-size: 14px; color: var(--l3); line-height: 20px; }
  .item span.need { color: var(--need); }
  .item span.work { color: var(--lamp); }
  .pin { position: absolute; right: 12px; bottom: 12px; font-style: normal; font-size: 13px; color: var(--l4); background: inherit; padding-left: 8px; }
  .lcaret { position: absolute; left: -12px; width: 3px; height: 32px; border-radius: 2px; background: var(--lamp); z-index: 2; transition: top var(--glide); pointer-events: none; }
  :global(.lm.mac) .arch { margin: 24px 0 8px -12px; }
</style>
