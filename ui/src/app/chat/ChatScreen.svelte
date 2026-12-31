<!-- Chat on the Mac and in a browser: one top row that never moves, and under it the list, the
     conversation and What it did, beside it when wide and over it when not. -->
<script lang="ts">
  import { keeps } from '../lib/contract';
  import { modelName } from '../lib/models';
  import { findLast } from '../lib/last';
  import { busy, canClose, takes } from '../lib/actions';
  import Icon from '../frame/Icon.svelte';
  import Skills from '../frame/Skills.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { clean, clock, COLOR, counting, profileName, headerState, shortFolder, status } from '../lib/words';
  import Did from './Did.svelte';
  import Side from './Side.svelte';
  import Talk from './Talk.svelte';
  import Unsent from './Unsent.svelte';
  import { grow } from './grow';
  import { EXAMPLES } from './examples';

  const shell = useShell();
  const key = $derived(shell.openId ?? 'new');
  const chat = $derived(shell.chat);
  const view = $derived(shell.openId ? shell.store.views[shell.openId] : undefined);
  const who = $derived(shell.who('chat'));
  const text = $derived(shell.store.drafts[key] ?? '');
  const running = $derived(!!chat && busy(chat));
  // A skill is always its own run.
  // Nothing goes in ahead of a message that already waits.
  const behind = $derived(!!view?.messages.some((m) => m.from === 'user' && m.state === 'sent' && !m.run));
  const next = $derived(running && (!takes(chat!) || behind || text.startsWith('/')));
  const gone = $derived(!shell.away && shell.gone);
  const heir = $derived(gone && chat && !running ? shell.heir(chat) : undefined);
  let talk = $state<Talk>();
  let box = $state<HTMLTextAreaElement>();

  const didRun = $derived(view?.runs.find((r) => r.id === shell.did) ?? findLast(view?.runs, (r) => r.steps > 0 || r.outcome === 'working') ?? view?.runs.at(-1));
  const didSteps = $derived(view?.steps.filter((s) => s.run === didRun?.id) ?? []);
  const column = $derived(shell.wide && !!chat && !shell.nodid);
  const over = $derived(!shell.wide && !!chat && shell.didSheet);
  const panel = $derived(column || over);
  $effect(() => {
    // Grown wide, the panel has its own column.
    if (shell.wide && shell.didSheet) shell.didSheet = false;
  });
  $effect(() => {
    void [text, shell.nolist, column];
    if (box) grow(box);
  });

  async function send() {
    if (!text.trim()) return;
    talk?.latest();
    await shell.send('chat', text);
    talk?.latest();
    box?.focus();
  }
  function typed(e: Event) {
    const area = e.currentTarget as HTMLTextAreaElement;
    const at = /(^|\s)@$/.test(area.value);
    if (at) area.value = area.value.slice(0, -1);
    const value = clean(area.value);
    if (value !== area.value) area.value = value;
    shell.store.draft(key, value);
    if (at) shell.pickProfile('chat', box!.closest('.box')!);
  }
  function enter(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !shell.picker) {
      e.preventDefault();
      void send();
    }
  }
</script>

<div class="chat" class:nolist={shell.nolist} class:beside={column}>
  <Side />
  <header class="chead">
    <h1 title={chat ? `${chat.title}\n${chat.folder}` : undefined} data-head={chat?.id}>{chat?.title ?? 'New chat'}</h1>
    <span class="state">{#if chat}<i class="ai-dot" style="background: {COLOR[chat.harness]}"></i>{profileName(shell.store.profiles, chat.profile, chat.harness)} · <span class:asks={!!chat.asks}>{headerState(chat, shell.away)}</span>{#if canClose(chat) && !shell.away}{' · '}<button class="open" title="What this means, and how to close it" onclick={() => shell.openInfo(chat)}>Open</button>{/if}{/if}</span>
    <button class="btn panel" disabled={!chat} aria-expanded={panel} aria-label={panel ? 'Hide What it did' : 'Show What it did'} title="{panel ? 'Hide' : 'Show'} What it did" onclick={() => shell.toggleDid()}>
      <Icon name={panel ? 'panelOn' : 'panel'} /><span class="k">⌥⌘B</span>
    </button>
  </header>
  <section class="conv" aria-label="Conversation">
    <Talk bind:this={talk} id={shell.openId}>
      {#snippet newchat()}
        <div class="newchat">
          <h2>What should we do?</h2>
          <p class="sub">Write below, or start from one of these.</p>
          {#each EXAMPLES as e (e)}
            <button class="btn" onclick={() => { shell.example(e); box?.focus(); }}>{e}</button>
          {/each}
          <button class="btn folder" data-folder aria-haspopup="menu" onclick={(ev) => { const r = ev.currentTarget.getBoundingClientRect(); shell.show(shell.folderItems(), r.left, r.bottom + 4); }}>
            <span class="sub">Folder</span> {shortFolder(shell.folder)} <Icon name="down" />
          </button>
        </div>
      {/snippet}
    </Talk>
    <div class="foot">
      <Unsent box={shell.openId ?? 'new'} />
      <div class="box">
        {#if gone && chat}
          <div class="status"><span>Its AI was removed.</span>{#if heir}<button class="btn" onclick={() => shell.give(chat.id)}>Give it to {heir.name}</button>{/if}</div>
        {/if}
        {#if shell.away}
          <div class="status"><span>Your Mac is away. You can read, not send.{#if shell.store.device.savedAt}{' '}{keeps(shell.store.device) ? 'Saved' : 'Last read'} {clock(shell.store.device.savedAt)}.{/if}</span></div>
        {:else if chat && chat.state === 'working'}
          <div class="status"><span class:asks={!!chat.asks}>{#if chat.asks}{status(chat).text}{:else}{profileName(shell.store.profiles, chat.profile, chat.harness)} is working, {counting(shell.store.now - (chat.began ?? shell.store.now))}{/if}</span><button class="btn" onclick={() => shell.stop(chat.id)}>Stop <span class="k">⌥.</span></button></div>
        {:else if chat && chat.state === 'queued'}
          <div class="status"><span>{status(chat).text}{#if chat.queuePlace}, number {chat.queuePlace} in line{/if}</span><button class="btn" onclick={() => shell.stop(chat.id)}>Stop <span class="k">⌥.</span></button></div>
        {:else if chat && chat.state === 'waiting'}
          <div class="status"><span>{status(chat).text}</span><button class="btn" onclick={() => shell.wait(chat.id)}>Cancel the wait <span class="k">⌥W</span></button></div>
        {/if}
        <div class="row">
          <textarea bind:this={box} rows="1" placeholder="Message" aria-label="Message" autocorrect="off" autocapitalize="off" value={text} readonly={shell.away} oninput={typed} onkeydown={enter}></textarea>
          <button class="btn quiet ai" data-who="chat" aria-haspopup="listbox" onclick={(e) => shell.pickProfile('chat', e.currentTarget.closest('.box')!)}>
            <span class="who"><span>{who.name}</span><small>{modelName(who.model)}</small></span><Icon name="down" />
          </button>
          <button class="btn main" disabled={shell.away || gone || !text.trim()} onclick={send}>{next ? 'Send next' : 'Send'} <span class="k">Return</span></button>
        </div>
      </div>
      <Skills where="chat" {box} {text} onpick={(t) => shell.store.draft(key, t)} />
    </div>
  </section>
  {#if over}<div class="scrim" role="presentation" onclick={() => shell.toggleDid()}></div>{/if}
  {#if panel}
    <aside class="did" class:over aria-label="What it did">
      <header><h2>What it did</h2></header>
      <Did run={didRun} steps={didSteps} />
    </aside>
  {/if}
</div>

<style>
  .chat { position: absolute; inset: 0; display: grid; grid-template: auto minmax(0, 1fr) / var(--list) minmax(0, 1fr) auto; column-gap: var(--gap); left: calc((100% - var(--frame)) / 2); right: calc((100% - var(--frame)) / 2); }
  .conv { grid-area: 2 / 2 / 3 / -1; display: flex; flex-direction: column; position: relative; min-height: 0; }
  /* Hidden, the list leaves its room to what is below the top row, which stays. */
  .nolist .conv { grid-column-start: 1; }
  .beside .conv { grid-column-end: 3; }
  .chead { grid-area: 1 / 2 / 2 / -1; align-self: start; display: flex; align-items: center; gap: 16px; height: var(--line-h); margin: var(--top) 0 24px; }
  .chead h1 { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .state { margin-left: auto; font-size: 14px; color: var(--l3); white-space: nowrap; flex: none; }
  :global(.lm.mac) .chead .btn { height: 36px; min-width: 36px; padding: 0 8px; }
  /* The title has the width to itself, on two lines if it needs them; who and how it stands go under it. */
  :global(.lm.tight) .chead { display: grid; grid-template: 'title panel' auto 'state panel' auto / minmax(0, 1fr) auto; gap: 0 16px; height: auto; margin-bottom: 4px; }
  :global(.lm.tight) .chead h1 { grid-area: title; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; white-space: normal; overflow-wrap: anywhere; }
  :global(.lm.tight) .chead .panel { grid-area: panel; align-self: start; }
  :global(.lm.tight) .state { grid-area: state; margin-left: 0; font-size: 13px; line-height: 20px; min-height: 20px; }
  .asks { color: var(--need); }
  .open { font-size: inherit; color: var(--l4); text-decoration: underline; text-decoration-color: var(--edge); text-underline-offset: 3px; min-height: 28px; }
  @media (hover: hover) and (pointer: fine) { .open:hover { color: var(--l1); } }
  .foot { padding-bottom: var(--bottom); position: relative; }
  .box { background: var(--plane); border-radius: var(--r2); box-shadow: 0 0 0 1px var(--edge); }
  .box:focus-within { box-shadow: 0 0 0 1px var(--lamp); }
  .row { display: flex; align-items: flex-end; gap: 8px; padding: 6px; }
  textarea { flex: 1; min-width: 120px; display: block; resize: none; padding: 4px 10px; margin-block: 0; font-size: 16px; line-height: 24px; color: var(--l1); max-height: 168px; outline: 0; }
  textarea::placeholder { color: var(--l4); }
  :global(.lm.mac) .row .ai { flex: 0 1 auto; max-width: 45%; }
  .who { display: flex; gap: 8px; align-items: baseline; overflow: hidden; }
  .status { display: flex; align-items: center; gap: 12px; justify-content: space-between; padding: 8px 8px 8px 16px; border-bottom: 1px solid var(--edge); font-size: 14px; color: var(--l2); }
  .newchat { display: grid; gap: 16px; }
  .newchat h2 + .sub { margin-top: -4px; }
  :global(.lm.mac) .newchat .btn { height: auto; min-height: 48px; margin: 0 0 0 -12px; justify-content: flex-start; padding: 8px 12px; white-space: normal; text-align: left; font-size: 16px; justify-self: stretch; }
  :global(.lm.mac) .newchat .folder { justify-self: start; min-height: 32px; font-size: 14px; }
  .did { grid-area: 2 / 3; width: calc(300px + 24px + 2 * var(--sb, 0px)); min-height: 0; padding-bottom: var(--bottom); overflow-y: auto; overscroll-behavior: contain; scrollbar-gutter: stable both-edges; margin-inline: calc(-12px - var(--sb, 0px)); padding-inline: 12px; }
  .did header { display: flex; align-items: center; height: 28px; margin-bottom: 12px; }
  /* Narrow, it slides over the chat and leaves the top row, with its button, free. */
  .did.over { grid-area: 2 / 1 / 3 / -1; justify-self: end; z-index: 5; width: min(380px, 100%); margin: 0; padding: 16px 20px; background: var(--plane); border-radius: var(--r2) var(--r2) 0 0; box-shadow: var(--shadow), 0 0 0 1px var(--edge); animation: slide var(--sheet); }
  .scrim { grid-area: 2 / 1 / 3 / -1; z-index: 4; margin-inline: calc(-1 * var(--m)); }
  @keyframes slide { from { transform: translateX(32px); opacity: 0; } }
</style>
