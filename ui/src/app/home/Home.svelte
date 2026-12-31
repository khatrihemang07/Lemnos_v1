<!-- Home on the Mac: one sentence, one line to find or ask, one list. -->
<script lang="ts">
  import { modelName } from '../lib/models';
  import { tick, untrack } from 'svelte';
  import { canCarryOn, taker } from '../lib/actions';
  import type { ChatRow } from '../lib/contract';
  import { useShell } from '../lib/shell.svelte';
  import Unsent from '../chat/Unsent.svelte';
  import Icon from '../frame/Icon.svelte';
  import AwayNote from '../states/AwayNote.svelte';
  import NewWaiting from '../states/NewWaiting.svelte';
  import NoProfile from '../states/NoProfile.svelte';
  import { clean, clock, groups, headline, plain, profileName, shortFolder, steps as stepWords } from '../lib/words';
  import Skills from '../frame/Skills.svelte';
  import { homeList } from './list';
  import { opened, rowWords } from './model';

  /** Arrowing through the list asks for no chat it only passes. */
  const SETTLE = 120;

  const shell = useShell();
  const who = $derived(shell.who('home'));
  const text = $derived(shell.find);
  const rows = $derived(homeList(groups(shell.store.rows), text, shell.away));
  const head = $derived(headline(shell.store.rows, shell.away && !shell.store.device.checking));
  const selected = $derived(rows.find((x) => x.id === shell.sel));
  $effect(() => {
    if (shell.sel && shell.store.loaded && !selected) shell.sel = null;
  });
  // Where the selected row is in the list: opening a chat may move it to another group.
  const selectedAt = $derived(rows.findIndex((x) => x.id === shell.sel));
  $effect(() => {
    // And again once it has opened.
    void [shell.sel, selectedAt, shell.sel && ready(shell.sel)];
    void tick().then(() => list?.querySelector('.row.sel')?.scrollIntoView?.({ block: 'nearest' }));
  });
  // The opened row says what was asked and answered: the chat is read once the selection rests.
  const reading = $derived(selected?.chat?.id);
  $effect(() => {
    const id = reading;
    if (!id) return;
    const rest = setTimeout(() => void shell.store.watch(id), SETTLE);
    return () => clearTimeout(rest);
  });
  /** It opens whole, when the chat is there, so that nothing moves after. */
  const ready = (id: string) => !!(shell.store.views[id] || shell.store.unread[id] || shell.away);

  let list = $state<HTMLDivElement>();
  let input = $state<HTMLInputElement>();
  let caret = $state({ top: 0, height: 0, on: false });
  function place() {
    const r = list?.querySelector<HTMLElement>('.row.sel');
    caret = r ? { top: r.offsetTop + 10, height: r.offsetHeight - 20, on: true } : untrack(() => ({ ...caret, on: false }));
  }
  $effect(() => {
    void [shell.sel, rows, shell.wide, shell.store.views, shell.store.unread];
    place();
  });
  $effect(() => {
    if (!list || typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(place);
    watch.observe(list);
    return () => watch.disconnect();
  });

  async function ask() {
    await shell.send('home', shell.find);
    input?.focus();
  }
  function typed(e: Event) {
    const field = e.currentTarget as HTMLInputElement;
    let value = clean(field.value);
    if (value !== field.value) field.value = value;
    const at = /(^|\s)@$/.test(value);
    // The box keeps what it showed unless told, so the @ is taken out of it too.
    if (at) {
      value = value.slice(0, -1);
      (e.currentTarget as HTMLInputElement).value = value;
    }
    shell.find = value;
    delete shell.store.unsent.home;
    shell.sel = value.trim() ? (homeList(groups(shell.store.rows), value, shell.away)[0]?.id ?? null) : null;
    if (at) shell.pickProfile('home', input!.parentElement!);
  }
  const steps = (c: ChatRow) => shell.store.views[c.id]?.steps.filter((s) => s.run === shell.store.views[c.id]?.runs.at(-1)?.id && s.state === 'done').length ?? 0;
  const chosen = (c: ChatRow) => `${profileName(shell.store.profiles, c.profile, c.harness)}${c.model ? `, ${modelName(c.model)}` : ''}`;
  function pickSkill(value: string) {
    shell.find = value;
    shell.sel = 'ask';
  }
  function folders(e: MouseEvent) {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    shell.show(shell.folderItems('home'), r.left, r.bottom + 4, 'Work folder');
  }
</script>

<div class="scroll">
  <div class="w">
    <h1 role="status">{#if shell.store.loaded && !shell.store.error}{head.lead}{#if head.need}{' '}<b>{head.need}</b>{:else if head.calm}{' '}{head.calm}{/if}{:else}&nbsp;{/if}</h1>
    <AwayNote />
    <NoProfile />
    <NewWaiting />
    {#if shell.store.error}
      <div class="banner" role="alert">{shell.store.error} <button class="btn" onclick={() => shell.store.refresh()}>Try again</button></div>
    {/if}
    <div class="line">
      <input bind:this={input} data-find value={text} readonly={shell.away} placeholder="Find or ask anything" aria-label="Find or ask anything" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" oninput={typed} />
      <button class="who" data-who="home" aria-haspopup="listbox" onclick={(e) => shell.pickProfile('home', e.currentTarget.parentElement!)}>
        <span>{who.name}</span><small>{modelName(who.model)}</small>
      </button>
      <button class="who folder" data-folder aria-haspopup="menu" aria-label="Work folder: {shell.homeFolder}" title={shell.homeFolder} disabled={shell.away} onclick={folders}><small>{shortFolder(shell.homeFolder)}</small><Icon name="down" /></button>
    </div>
    <Skills where="home" box={input} {text} onpick={pickSkill} />
    <Unsent box="home" />
    <div class="list" bind:this={list}>
      <div class="c" style="opacity: {caret.on ? 1 : 0}; transform: translateY({caret.top}px); height: {caret.height}px"></div>
      {#each rows as x, i (x.id)}
        {@const c = x.chat}
        {@const on = shell.sel === x.id}
        {@const gap = i > 0 && rows[i - 1]!.group !== x.group && x.group !== 'ask'}
        {@const w = c ? rowWords(c, shell.store.now, shell.away) : null}
        {@const open = on && (!c || ready(c.id))}
        <div
          class="row {w?.tone ?? ''}"
          class:sel={on}
          class:open
          class:gap
          data-row={x.id}
          data-title={c?.title}
          data-chat={c?.id}
          role="button"
          tabindex="-1"
          onclick={(e) => { if ((e.target as Element).closest('button')) return; if (c) shell.open(c.id); else void ask(); }}
          onkeydown={() => {}}
        >
          {#if c}
            <span class="t">{c.title}</span><span class="s">{w!.text === 'Done' ? (shell.wide ? chosen(c) : plain(c.latest) || w!.text) : w!.text}</span><span class="lw">{plain(c.latest)}</span><span class="e">{w!.when}</span>
          {:else}
            <span class="t">Ask {who.name}: {text.trim()}</span><span class="s">{modelName(who.model)}</span><span class="lw"></span><span class="e">New{#if !on}{' '}<span class="key">⌘⏎</span>{/if}</span>
          {/if}
          {#if open}
            <div class="more">
              {#if c}
                {@const o = opened(c, shell.store.views[c.id], profileName(shell.store.profiles, c.profile, c.harness))}
                {#if c.state !== 'idle'}
                  <p class="state">{w!.text}{#if c.state === 'working' && !c.asks && !shell.away}<span class="seg" role="img" aria-label="{stepWords(steps(c))} done">{#each { length: steps(c) } as _, j (j)}<i></i>{/each}<i class="g"></i></span>{/if}</p>
                {/if}
                {#if o.ask}<p class="ask">{o.ask}</p>{/if}
                {#if o.reason}<p>{o.reason}</p>{/if}
                {#if o.answer}<p class="answer">{o.answer}</p>{/if}
                <div class="foot">
                  <small class="facts">{o.facts.join(' · ')}</small>
                  <span class="a">
                    <button class="btn main" onclick={() => shell.open(c.id)}>Open <span class="k">⏎</span></button>
                    {#if !shell.away}
                      {#if c.state === 'working' || c.state === 'queued'}
                        <button class="btn" onclick={() => shell.stop(c.id)}>Stop <span class="k">⌥.</span></button>
                      {:else if c.state === 'limited' || c.state === 'waiting'}
                        {@const to = taker(c, shell.store.profiles)}
                        {#if to}<button class="btn" onclick={() => shell.give(c.id)}>Give to {to.name}{#if !text.trim()}{' '}<span class="k">⌘⏎</span>{/if}</button>{/if}
                        {#if c.state === 'waiting'}
                          <button class="btn" onclick={() => shell.wait(c.id)}>{c.resetsAt ? `Cancel the ${clock(c.resetsAt)} try` : 'Cancel the wait'} <span class="k">⌥W</span></button>
                        {:else if c.resetsAt}
                          <button class="btn" onclick={() => shell.wait(c.id)}>Wait until {clock(c.resetsAt)} <span class="k">⌥W</span></button>
                        {/if}
                      {:else if canCarryOn(c)}
                        <button class="btn" onclick={() => shell.run('carryOn', { chat: c.id })}>Carry on</button>
                      {/if}
                    {/if}
                  </span>
                </div>
              {:else}
                <p>Starts a new chat in {shell.homeFolder}. Type @ to choose another profile.</p>
                <div class="foot">
                  <small class="facts">{who.name} · {modelName(who.model)}</small>
                  <span class="a"><button class="btn main" onclick={ask}>Send <span class="k">⏎</span></button></span>
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {:else}
        {#if shell.store.loaded && !shell.store.error}
          <p class="sub">{text.trim() ? 'Nothing matches.' : 'No chats yet. Write what you want done and press Return.'}</p>
        {/if}
      {/each}
    </div>
    <p class="hint">{shell.sel && shell.sel !== 'ask' && text.trim() && !shell.away ? '⏎ opens the chat, ⌘⏎ starts a new one with your words. ↑ ↓ move, Escape clears the line.' : shell.sel ? '↑ ↓ move, → goes to the buttons, Escape goes back to the line.' : 'Type to find or ask. @ changes the AI. ↓ goes to your chats.'}</p>
  </div>
</div>

<style>
  .scroll { position: absolute; inset: 0; overflow-y: auto; overscroll-behavior: contain; scrollbar-gutter: stable both-edges; }
  .w { width: var(--frame); margin: 0 auto; padding: var(--top) 0 var(--bottom); }
  h1 { margin: 0 0 24px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  h1 b { color: var(--need); font-weight: 600; }
  .banner { background: var(--need-soft); color: var(--l1); border-radius: var(--r2); padding: 10px 16px; margin-bottom: 12px; }
  .line { display: flex; align-items: center; gap: 16px; height: 72px; box-shadow: inset 0 -1px var(--edge); }
  .line:focus-within { box-shadow: inset 0 -1px color-mix(in srgb, var(--lamp) 55%, transparent); }
  input { flex: 1; font-size: 32px; font-weight: 500; letter-spacing: -.02em; color: var(--l1); caret-color: var(--lamp); outline: 0 !important; }
  input::placeholder { color: var(--l4); }
  .who { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 12px; margin-right: -12px; border-radius: 8px; white-space: nowrap; font-size: 14px; color: var(--l3); }
  .who small { font-size: 13px; color: var(--l4); }
  @media (hover: hover) and (pointer: fine) { .who:hover { background: var(--plane); } }
  .folder { margin-left: -16px; }
  /* One title column for all rows, as wide as the titles need, so the answers still line up. */
  .list { margin-top: 16px; position: relative; display: grid; grid-template-columns: fit-content(58%) minmax(0, 1fr) 84px; column-gap: 24px; align-content: start; }
  .list > p { grid-column: 1 / -1; }
  .c { position: absolute; left: -12px; top: 0; width: 3px; border-radius: 2px; background: var(--lamp); transition: transform var(--glide), height var(--glide), opacity 120ms; pointer-events: none; }
  .row { display: grid; grid-column: 1 / -1; grid-template-columns: subgrid; gap: 0 24px; align-content: center; align-items: center; min-height: 48px; margin: 0 -12px; padding: 0 12px; border-radius: 12px; font-size: 16px; cursor: pointer; }
  .row > span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .t { color: var(--l1); font-weight: 500; }
  .s { color: var(--l3); font-size: 14px; }
  .lw { display: none; color: var(--l3); font-size: 14px; }
  :global(.wide) .list { grid-template-columns: fit-content(42%) fit-content(22%) minmax(0, 1fr) 84px; }
  :global(.wide) .row > .lw { display: block; }
  .row.open > .s, .row.open > .lw { display: none; }
  /* The opened title no longer counts for the column's width, so this unseen copy does: nothing moves. */
  .row.open::after { content: attr(data-title); grid-column: 1; height: 0; overflow: hidden; visibility: hidden; white-space: nowrap; font-weight: 500; }
  .row.open > .t { grid-column: 1 / -2; white-space: normal; overflow-wrap: anywhere; }
  .row.open > .e { grid-column: -2; align-self: start; line-height: 24px; }
  .row.need .s { color: var(--need); }
  .row.good .s { color: var(--good); }
  .row.work .s { color: var(--l2); }
  .e { color: var(--l3); font-size: 14px; text-align: right; }
  .key { margin-left: 4px; color: var(--l2); }
  .row.gap { margin-top: 16px; }
  .row.sel { scroll-margin-block: 16px var(--bottom); background: var(--lit); padding-top: 16px; padding-bottom: 16px; }
  .more { grid-column: 1 / -1; display: flex; flex-direction: column; gap: 8px; min-width: 0; padding-top: 8px; animation: un 180ms ease-out; cursor: default; }
  @keyframes un { from { opacity: 0; transform: translateY(-4px); } }
  .more p { color: var(--l2); font-size: 14px; line-height: 24px; max-width: 90ch; overflow-wrap: anywhere; }
  .more .ask { color: var(--l3); }
  .more .answer { color: var(--l1); display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .row.need .more .state { color: var(--need); }
  .foot { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 24px; }
  .facts { flex: 1; min-width: 0; font-size: 13px; color: var(--l3); }
  .more .a { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; margin-left: auto; }
  .more :global(.btn .k) { display: inline-block; }
  .more :global(.btn.main .k) { border: 0; background: color-mix(in srgb, currentColor 13%, transparent); }
  .seg { display: flex; gap: 4px; margin-top: 8px; }
  .seg i { width: 26px; height: 3px; border-radius: 2px; background: var(--lamp); }
  .seg .g { animation: lm-pulse 1.4s ease-in-out infinite; }
  .hint { margin: 16px 0 0; font-size: 13px; color: var(--l4); }
</style>
