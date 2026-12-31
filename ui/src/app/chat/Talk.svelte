<!-- The scrolling conversation. It stays at the end while new words arrive, unless you left it. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../frame/Icon.svelte';
  import { findLastIndex } from '../lib/last';
  import { busy } from '../lib/actions';
  import { turns } from '../lib/conversation';
  import { useShell } from '../lib/shell.svelte';
  import Turn from './Turn.svelte';
  import Question from './Question.svelte';
  import Waiting from './Waiting.svelte';

  let { id, newchat }: { id: string | null; newchat?: import('svelte').Snippet } = $props();
  const shell = useShell();
  const view = $derived(id ? shell.store.views[id] : undefined);
  const chat = $derived(shell.store.row(id));
  const list = $derived(view ? turns(view) : []);
  /** The run that answered what was said: its own, else the next one after it. */
  const answered = (i: number) => {
    const message = list[i]!.message;
    if (message?.from !== 'user') return undefined;
    return view?.runs.find((r) => r.id === message.run) ?? list.slice(i + 1).find((t) => t.run)?.run;
  };
  /** What you asked, while its answer fills the view and your own row is above it. */
  let asked = $state<{ row: HTMLElement; text: string }>();
  function lookUp() {
    if (!box) return;
    const seen = box.getBoundingClientRect();
    let own: HTMLElement | undefined;
    let found: typeof asked;
    for (const el of box.querySelectorAll<HTMLElement>('.you[data-turn], .ai[data-turn]')) {
      if (el.classList.contains('you')) {
        own = el;
        continue;
      }
      const r = el.getBoundingClientRect();
      if (own && r.top <= seen.top + 40 && r.bottom >= seen.top + seen.height / 2) {
        if (own.getBoundingClientRect().bottom <= seen.top + 4) found = { row: own, text: own.querySelector('.text')?.textContent ?? '' };
        break;
      }
    }
    asked = found;
  }
  function jump() {
    if (!box || !asked) return;
    end = false;
    const top = box.scrollTop + asked.row.getBoundingClientRect().top - box.getBoundingClientRect().top - 8;
    glide(top);
  }
  const places = new Map<string, number>();
  let end = $state(true);
  /** Something came in below while you read above. */
  let news = $state(false);
  let last = '';
  const still = () => document.documentElement.dataset.motion === 'reduce' || !!globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
  function glide(to: number) {
    if (typeof box!.scrollTo === 'function') box!.scrollTo({ top: to, behavior: still() ? 'auto' : 'smooth' });
    else box!.scrollTop = to;
  }
  $effect(() => {
    const message = view?.messages.at(-1);
    const step = view?.steps.at(-1);
    const now = `${id} ${message?.id} ${message?.text.length} ${step?.id} ${step?.state} ${chat?.asks?.id}`;
    if (now !== last && last.startsWith(`${id} `) && !untrack(() => end)) news = true;
    last = now;
  });
  $effect(() => {
    if (end) news = false;
  });
  let box = $state<HTMLDivElement>();
  let inner = $state<HTMLDivElement>();
  let shown: string | null | undefined;

  const atEnd = () => !box || box.scrollHeight - box.scrollTop - box.clientHeight < 48;
  function toLatest() {
    // On a phone a box that kept the focus without its keyboard would bring the keyboard back.
    if (shell.phone && !('keyboard' in document.documentElement.dataset))
      (document.activeElement as HTMLElement | null)?.blur();
    if (box) glide(box.scrollHeight);
  }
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
  let top = 0;
  // Only a scroll upwards leaves the end: told of late, our own to the end may find that a note
  // below has taken room since.
  const follows = () => atEnd() || (end && box!.scrollTop >= top);
  function scrolled() {
    end = follows();
    top = box!.scrollTop;
    lookUp();
    void further();
    if (shown) {
      if (end) places.delete(shown);
      else places.set(shown, box!.scrollTop);
    }
  }

  // Before the page changes, note whether we follow the end; after it, follow or restore.
  $effect.pre(() => {
    void list;
    void [chat?.asks?.id, chat?.running, chat?.state];
    // Also a scroll not yet told of.
    if (box && shown === id) end = untrack(follows);
  });
  $effect(() => {
    void list;
    void [chat?.asks?.id, chat?.running, chat?.state];
    if (!box || (id && !view)) return;
    if (shown !== id) {
      shown = id;
      const at = id ? places.get(id) : 0;
      box.scrollTop = at ?? box.scrollHeight;
      end = atEnd();
    } else if (end) box.scrollTop = box.scrollHeight;
    lookUp();
  });
  // A question is read from its beginning, also when it is taller than the view.
  let questioned = '';
  $effect(() => {
    void list;
    const key = chat?.asks ? `${id} ${chat.asks.id}` : '';
    if (!key || key === questioned || !box || !view) return;
    const question = box.querySelector('.question');
    if (!question) return;
    if (!atEnd()) {
      questioned = key;
      return;
    }
    // Below the line that holds your message.
    const over = question.getBoundingClientRect().top - box.getBoundingClientRect().top - 38;
    // One that fits is looked at again: what was done before it may still be on its way.
    if (over >= 0) return;
    questioned = key;
    box.scrollTop += over;
    end = atEnd();
    lookUp();
  });
  $effect(() => {
    if (!inner || typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(() => end && box && id && (box.scrollTop = box.scrollHeight));
    watch.observe(inner);
    watch.observe(box!);
    return () => watch.disconnect();
  });
</script>

<div class="wrap">
{#if asked}<button class="asked" title="Go to your message" onclick={jump}><span>{asked.text}</span></button>{/if}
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
          answer={answered(i)}
          tail={i === findLastIndex(list, (t) => t.run || t.message?.from === 'ai')}
          held={!busy(chat) && list.some((t) => t.message?.from === 'user' && t.message.state === 'sent')}
        />
      {/each}
      {#if chat.state === 'stopped' && chat.running && !shell.away}
        <p class="left" role="status">
          {chat.running === 1 ? '1 command is' : `${chat.running} commands are`} still running
          <button class="btn" onclick={() => shell.endLeft(chat.id)}>{chat.running === 1 ? 'End it' : 'End them'}</button>
        </p>
      {/if}
      {#if chat.asks}
        {#key chat.asks.id}<Question {chat} asks={chat.asks} />{/key}
      {/if}
      <Waiting chat={id} messages={view?.messages} />
    {/if}
  </div>
</div>
<button class="latest" class:show={!end} class:news inert={end} aria-label="Go to the latest" title="{news ? 'New below. ' : ''}Go to the latest" onpointerdown={(e) => e.preventDefault()} onclick={toLatest}><Icon name="arrowDown" /></button>
</div>

<style>
  .wrap { flex: 1; min-height: 0; display: flex; flex-direction: column; position: relative; }
  /* Over the words, so that nothing moves when it comes and goes. */
  .asked { position: absolute; z-index: 2; top: 0; left: 0; right: 0; height: 30px; display: flex; align-items: center; background: var(--ground); box-shadow: 0 1px 0 var(--line); font-size: 13px; color: var(--l3); }
  .asked span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  :global(.lm.phone) .asked { padding: 0 20px; }
  /* The words go soft into the message box rather than being cut there. */
  .wrap::after { content: ''; position: absolute; left: 0; right: 0; bottom: 0; height: 24px; background: linear-gradient(transparent, var(--ground)); pointer-events: none; }
  /* Opaque in every state: nothing shows through it. */
  .latest { position: absolute; z-index: 2; bottom: 12px; right: 0; width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; background: var(--raised); color: var(--l1); box-shadow: 0 0 0 1px var(--edge), var(--shadow); opacity: 0; visibility: hidden; transition: opacity 180ms ease, visibility 180ms; }
  .latest.show { opacity: 1; visibility: visible; }
  @media (hover: hover) and (pointer: fine) { .latest:hover { background: color-mix(in srgb, var(--lamp) 16%, var(--raised)); } }
  .latest:active { background: color-mix(in srgb, var(--lamp) 28%, var(--raised)); }
  .latest.news::after { content: ''; position: absolute; top: 1px; right: 1px; width: 8px; height: 8px; border-radius: 50%; background: var(--lamp); }
  :global(.lm.phone) .latest { width: 48px; height: 48px; right: 20px; bottom: 4px; }
  .left { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 12px; font-size: 13px; color: var(--l3); }
  :global(.lm.phone) .left { margin: 16px 0; }
  .unread { color: var(--l3); font-size: 16px; }
  .talk { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; scrollbar-gutter: stable both-edges; }
  .turns { display: flex; flex-direction: column; gap: 24px; padding-bottom: 24px; font-size: var(--read); line-height: 1.6; overflow-wrap: anywhere; }
  :global(.lm.mac) .talk { margin-inline: calc(-12px - var(--sb, 0px)); padding-inline: 12px; }
  :global(.lm.phone) .talk { overflow-x: hidden; scrollbar-gutter: auto; touch-action: pan-y; padding: 24px 20px 16px; }
  :global(.lm.phone) .turns { display: block; padding: 0; }
</style>
