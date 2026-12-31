<!-- Home on the Mac: one sentence, one line to find or ask, one list. -->
<script lang="ts">
  import { modelName } from '../lib/models';
  import { tick, untrack } from 'svelte';
  import { canCarryOn, taker } from '../lib/actions';
  import type { ChatRow } from '../lib/contract';
  import { useShell } from '../lib/shell.svelte';
  import Unsent from '../chat/Unsent.svelte';
  import AwayNote from '../states/AwayNote.svelte';
  import NewWaiting from '../states/NewWaiting.svelte';
  import NoProfile from '../states/NoProfile.svelte';
  import { clock, groups, headline, plain, profileName, steps as stepWords } from '../lib/words';
  import { homeList } from './list';
  import { detail, rowWords } from './model';

  const shell = useShell();
  const who = $derived(shell.who('home'));
  const text = $derived(shell.find);
  const rows = $derived(homeList(groups(shell.store.rows), text, shell.away));
  const head = $derived(headline(shell.store.rows, shell.away && !shell.store.device.checking));
  const selected = $derived(rows.find((x) => x.id === shell.sel));
  const working = $derived(selected?.chat && (selected.chat.state === 'working' || selected.chat.state === 'queued') ? selected.chat.id : null);
  $effect(() => {
    if (shell.sel && shell.store.loaded && !selected) shell.sel = null;
  });
  // Where the selected row is in the list: opening a chat may move it to another group.
  const selectedAt = $derived(rows.findIndex((x) => x.id === shell.sel));
  $effect(() => {
    void [shell.sel, selectedAt];
    void tick().then(() => list?.querySelector('.row.sel')?.scrollIntoView?.({ block: 'nearest' }));
  });
  // The opened row of a working chat shows what was asked and how far it is.
  $effect(() => {
    if (working) void shell.store.watch(working);
  });

  let list = $state<HTMLDivElement>();
  let input = $state<HTMLInputElement>();
  let caret = $state({ top: 0, height: 0, on: false });
  function place() {
    const r = list?.querySelector<HTMLElement>('.row.sel');
    caret = r ? { top: r.offsetTop + 10, height: r.offsetHeight - 20, on: true } : untrack(() => ({ ...caret, on: false }));
  }
  $effect(() => {
    void [shell.sel, rows, shell.wide, shell.store.views];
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
    let value = (e.currentTarget as HTMLInputElement).value;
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
      <input bind:this={input} data-find value={text} readonly={shell.away} placeholder="Find or ask anything" aria-label="Find or ask anything" autocomplete="off" spellcheck="false" oninput={typed} />
      <button class="who" data-who="home" aria-haspopup="listbox" onclick={(e) => shell.pickProfile('home', e.currentTarget.parentElement!)}>
        <span>{who.name}</span><small>{modelName(who.model)}</small>
      </button>
    </div>
    <Unsent box="home" />
    <div class="list" bind:this={list}>
      <div class="c" style="opacity: {caret.on ? 1 : 0}; transform: translateY({caret.top}px); height: {caret.height}px"></div>
      {#each rows as x, i (x.id)}
        {@const c = x.chat}
        {@const on = shell.sel === x.id}
        {@const gap = i > 0 && rows[i - 1]!.group !== x.group && x.group !== 'ask'}
        {@const w = c ? rowWords(c, shell.store.now, shell.away) : null}
        <div
          class="row {w?.tone ?? ''}"
          class:sel={on}
          class:gap
          data-row={x.id}
          data-chat={c?.id}
          role="button"
          tabindex="-1"
          onclick={(e) => { if ((e.target as Element).closest('button')) return; if (c) shell.open(c.id); else void ask(); }}
          onkeydown={() => {}}
        >
          {#if c}
            <span class="t">{c.title}</span><span class="s">{w!.text === 'Done' ? (shell.wide ? chosen(c) : plain(c.latest) || w!.text) : w!.text}</span><span class="lw">{plain(c.latest)}</span><span class="e">{w!.when}</span>
          {:else}
            <span class="t">Ask {who.name}: {text.trim()}</span><span class="s">{modelName(who.model)}</span><span class="lw"></span><span class="e">New</span>
          {/if}
          {#if on}
            <div class="more">
              {#if c}
                <p>
                  {detail(c, shell.store.views[c.id])}
                  {#if c.state === 'working' && !shell.away}<span class="seg" role="img" aria-label="{stepWords(steps(c))} done">{#each { length: steps(c) } as _, j (j)}<i></i>{/each}<i class="g"></i></span>{/if}
                  <small class="with">{chosen(c)}</small>
                </p>
                <span class="a">
                  <button class="btn main" onclick={() => shell.open(c.id)}>Open <span class="k">⏎</span></button>
                  {#if !shell.away}
                    {#if c.state === 'working' || c.state === 'queued'}
                      <button class="btn" onclick={() => shell.stop(c.id)}>Stop <span class="k">⌥.</span></button>
                    {:else if c.state === 'limited' || c.state === 'waiting'}
                      {@const to = taker(c, shell.store.profiles)}
                      {#if to}<button class="btn" onclick={() => shell.give(c.id)}>Give to {to.name} <span class="k">⌘⏎</span></button>{/if}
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
              {:else}
                <p>Starts a new chat in the Lemnos folder. Type @ to choose another profile.<small class="with">{who.name}, {modelName(who.model)}</small></p>
                <span class="a"><button class="btn main" onclick={ask}>Send <span class="k">⏎</span></button></span>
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
    <p class="hint">{shell.sel ? '↑ ↓ move, → goes to the buttons, Escape goes back to the line.' : 'Type to find or ask. @ changes the AI. ↓ goes to your chats.'}</p>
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
  .list { margin-top: 16px; position: relative; }
  .c { position: absolute; left: -12px; top: 0; width: 3px; border-radius: 2px; background: var(--lamp); transition: transform var(--glide), height var(--glide), opacity 120ms; pointer-events: none; }
  .row { display: grid; grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr) 84px; gap: 0 24px; align-content: center; align-items: center; min-height: 48px; margin: 0 -12px; padding: 0 12px; border-radius: 12px; font-size: 16px; cursor: pointer; }
  .row > span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .t { color: var(--l1); font-weight: 500; }
  .s { color: var(--l3); font-size: 14px; }
  .lw { display: none; color: var(--l3); font-size: 14px; }
  :global(.wide) .row { grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr) minmax(0, 1.4fr) 84px; }
  :global(.wide) .row > .lw { display: block; }
  :global(.wide) .row.sel > .lw { visibility: hidden; }
  .row.need .s { color: var(--need); }
  .row.good .s { color: var(--good); }
  .row.work .s { color: var(--l2); }
  .e { color: var(--l3); font-size: 14px; text-align: right; }
  .row.gap { margin-top: 16px; }
  .row.sel { scroll-margin-block: 16px var(--bottom); background: var(--lit); padding-top: 16px; padding-bottom: 16px; }
  .more { grid-column: 1 / -1; display: flex; align-items: flex-end; gap: 24px; padding-top: 8px; animation: un 180ms ease-out; cursor: default; }
  @keyframes un { from { opacity: 0; transform: translateY(-4px); } }
  .more p { flex: 1; color: var(--l2); font-size: 14px; line-height: 24px; max-width: 70ch; display: block; overflow-wrap: anywhere; }
  .more .a { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; flex: none; margin-left: auto; }
  .more :global(.btn .k) { display: inline-block; }
  .more :global(.btn.main .k) { border: 0; background: color-mix(in srgb, currentColor 13%, transparent); }
  .with { display: block; margin-top: 8px; font-size: 13px; color: var(--l4); }
  .seg { display: flex; gap: 4px; margin-top: 8px; }
  .seg i { width: 26px; height: 3px; border-radius: 2px; background: var(--lamp); }
  .seg .g { animation: lm-pulse 1.4s ease-in-out infinite; }
  .hint { margin: 16px 0 0; font-size: 13px; color: var(--l4); }
</style>
