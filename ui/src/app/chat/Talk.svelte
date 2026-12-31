<!-- The scrolling conversation. It stays at the end while new words arrive, unless you left it. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { findLastIndex } from '../lib/last';
  import { busy } from '../lib/actions';
  import { turns } from '../lib/conversation';
  import { useShell } from '../lib/shell.svelte';
  import Turn from './Turn.svelte';
  import Waiting from './Waiting.svelte';

  let { id, column = false, beside, end = $bindable(true), newchat }: { id: string | null; column?: boolean; beside?: string; end?: boolean; newchat?: import('svelte').Snippet } = $props();
  const shell = useShell();
  const view = $derived(id ? shell.store.views[id] : undefined);
  const chat = $derived(shell.store.row(id));
  const list = $derived(view ? turns(view) : []);
  const places = new Map<string, number>();
  let box = $state<HTMLDivElement>();
  let inner = $state<HTMLDivElement>();
  let shown: string | null | undefined;

  const atEnd = () => !box || box.scrollHeight - box.scrollTop - box.clientHeight < 48;
  export const latest = () => {
    if (box) box.scrollTop = box.scrollHeight;
    end = true;
  };
  // Near the top, earlier messages and steps are read; what is being read stays where it is.
  async function further() {
    if (!id || !(view?.older || view?.olderMessages) || !box || box.scrollTop > 200) return;
    const from = box.scrollHeight - box.scrollTop;
    await shell.store.older(id);
    await tick();
    if (box && !end) box.scrollTop = box.scrollHeight - from;
  }
  function scrolled() {
    end = atEnd();
    void further();
    if (shown) {
      if (end) places.delete(shown);
      else places.set(shown, box!.scrollTop);
    }
  }

  // Before the page changes, note whether we follow the end; after it, follow or restore.
  $effect.pre(() => {
    void list;
    if (box && shown === id) end = atEnd();
  });
  $effect(() => {
    void list;
    if (!box || (id && !view)) return;
    if (shown !== id) {
      shown = id;
      const at = id ? places.get(id) : 0;
      box.scrollTop = at ?? box.scrollHeight;
      end = atEnd();
    } else if (end) box.scrollTop = box.scrollHeight;
  });
  $effect(() => {
    if (!inner || typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(() => end && box && id && (box.scrollTop = box.scrollHeight));
    watch.observe(inner);
    watch.observe(box!);
    return () => watch.disconnect();
  });
</script>

<div class="talk" bind:this={box} onscroll={scrolled}>
  <div class="turns" bind:this={inner}>
    {#if !id}
      <Waiting />
      {@render newchat?.()}
    {:else if !view && shell.store.outbox.sent.some((e) => e.input.chat === id)}
      <!-- Taken by the Mac, its chat not yet read: what was sent stays on screen. -->
      <Waiting chat={id} />
    {:else if chat && !view && shell.store.unread[id]}
      <p class="unread" role="status">{shell.store.unread[id]}</p>
    {:else if chat}
      {#each list as turn, i (turn.key)}
        <Turn
          {turn}
          {chat}
          {column}
          {beside}
          tail={i === findLastIndex(list, (t) => t.run || t.message?.from === 'ai')}
          queued={busy(chat) && turn.message?.from === 'user' && turn.message.state === 'sent'}
          held={!busy(chat) && list.some((t) => t.message?.from === 'user' && t.message.state === 'sent')}
        />
      {/each}
      <Waiting chat={id} messages={view?.messages} />
    {/if}
  </div>
</div>

<style>
  .unread { color: var(--l3); font-size: 16px; }
  .talk { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; scrollbar-gutter: stable both-edges; }
  .turns { display: flex; flex-direction: column; gap: 24px; padding-bottom: 24px; font-size: var(--read); line-height: 1.6; overflow-wrap: anywhere; }
  :global(.lm.mac) .talk { margin-inline: calc(-12px - var(--sb, 0px)); padding-inline: 12px; }
  :global(.lm.phone) .talk { overflow-x: hidden; scrollbar-gutter: auto; touch-action: pan-y; padding: 24px 20px 16px; }
  :global(.lm.phone) .turns { display: block; padding: 0; }
</style>
