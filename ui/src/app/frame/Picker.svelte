<!-- Who answers: the harnesses across the top, and below, every model of every account one has.
     Beside the box that asked on the Mac, where typing stays in the box and narrows it; a sheet on
     a phone. -->
<script lang="ts">
  import { found, grouped, jump, lately, type Option } from '../lib/models';
  import { placeList } from './place';
  import { useShell } from '../lib/shell.svelte';
  import { COLOR, HARNESS } from '../lib/words';
  import Icon from './Icon.svelte';
  import Sheet from './Sheet.svelte';

  /** A list too long to look through: it can be typed into, and starts with what was used. */
  const LONG = 8;
  const shell = useShell();
  const where = $derived(shell.picker?.where ?? 'home');
  const key = $derived(where === 'home' ? 'home' : (shell.openId ?? 'new'));
  const now = $derived(shell.who(where));
  const groups = $derived(grouped(shell.store.profiles, HARNESS));
  let typed = $state('');
  let tab = $state('');
  let r = $state(0);
  let el = $state<HTMLDivElement>();
  let style = $state('');

  const on = $derived(groups.find((g) => g.harness === tab) ?? groups[0]);
  const used = $derived(on && on.options.length > LONG ? lately(on, shell.store.rows) : []);
  const list = $derived.by(() => {
    if (!on) return [];
    const fit = found(on, typed);
    return [...used.filter((o) => fit.includes(o)), ...fit.filter((o) => !used.includes(o))];
  });
  /** As tall for every harness, so that nothing moves from under the pointer between them. */
  const most = $derived(Math.max(1, ...groups.map((g) => g.options.length)));
  const chosen = (o: Option) => o.profile === now.id && o.id === now.model;

  /** Starts from what is chosen now, else from what this harness was last used with. */
  function show(harness: string) {
    tab = harness;
    const last = on && lately(on, shell.store.rows, 1)[0];
    const at = list.findIndex(chosen);
    r = typed ? 0 : Math.max(0, at < 0 && last ? list.indexOf(last) : at);
  }
  let open = false;
  $effect(() => {
    const is = !!shell.picker;
    if (is === open) return;
    open = is;
    typed = '';
    if (is) show(shell.store.profiles.find((p) => p.id === now.id)?.harness ?? '');
  });
  $effect(() => {
    const p = shell.picker;
    if (!p || !el || shell.phone) return;
    void [most, groups.length];
    el.style.maxHeight = 'none';
    const { top, height } = placeList(p.anchor, el.offsetHeight, innerHeight);
    style = `left: ${p.anchor.left}px; top: ${top}px; max-height: ${height}px`;
  });
  $effect(() => {
    void [r, list, el, style];
    el?.querySelector('.pick[aria-selected=true]')?.scrollIntoView?.({ block: 'nearest' });
  });

  function choose(o: Option | undefined) {
    if (!o) return;
    shell.choose(key, o.profile, o.id);
    const box = where === 'home' ? '[data-find]' : 'textarea[aria-label=Message]';
    shell.picker = null;
    if (!shell.phone) document.querySelector<HTMLElement>(box)?.focus();
  }
  function type(text: string) {
    typed = text;
    if (on) show(jump(groups, on, typed).harness);
  }
  function side(by: number) {
    const some = groups.filter((g) => g === on || found(g, typed).length);
    const next = some[(some.findIndex((g) => g === on) + by + some.length) % some.length];
    if (next) show(next.harness);
  }
  function keys(e: KeyboardEvent) {
    if (!shell.picker || shell.phone) return;
    const eat = () => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      eat();
      r = (r + (e.key === 'ArrowDown' ? 1 : -1) + list.length) % (list.length || 1);
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      eat();
      side(e.key === 'ArrowRight' ? 1 : -1);
    } else if (e.key === 'Enter') {
      eat();
      choose(list[r]);
    } else if (e.key === 'Escape') {
      eat();
      shell.picker = null;
    } else if (e.key === 'Tab') shell.picker = null;
    else if (e.key === 'Backspace' && typed) {
      eat();
      type(typed.slice(0, -1));
    } else if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
      eat();
      type(typed + e.key);
    }
  }
  function outside(e: PointerEvent) {
    if (shell.picker && !shell.phone && !(e.target as Element).closest('.picker, [data-who]')) shell.picker = null;
  }
</script>

<svelte:window onkeydowncapture={keys} onpointerdowncapture={outside} />

{#snippet both()}
  <div class="top">
    <div class="tabs" role="tablist" aria-label="Harness">
      {#each groups as g (g.harness)}
        <button class="tab" role="tab" tabindex={shell.phone ? 0 : -1} aria-selected={g === on} disabled={g !== on && !found(g, typed).length} onclick={() => show(g.harness)}>
          <i class="ai-dot" style="background: {COLOR[g.harness]}"></i>{g.name}
        </button>
      {/each}
    </div>
    {#if shell.phone && most > LONG}
      <input type="search" value={typed} oninput={(e) => type(e.currentTarget.value)} placeholder="Find a model" aria-label="Find a model" autocomplete="off" spellcheck="false" />
    {/if}
  </div>
  <div class="models" role="listbox" aria-label="Choose profile and model" style="--rows: {Math.min(most, LONG)}; --name: {Math.max(0, ...(on?.options ?? []).map((o) => o.account.length))}ch">
    {#each list as m, i (m.profile + ' ' + m.id)}
      {@const is = chosen(m)}
      <button class="pick" role="option" tabindex={shell.phone ? 0 : -1} aria-selected={shell.phone ? is : i === r} onclick={() => choose(m)}>
        <span class="mark">{#if is}<Icon name="check" />{/if}</span>
        {#if on && on.accounts > 1}<b>{m.account}</b>{/if}<span title={m.id}>{m.name}</span>
        {#if m.full}<small>{m.full}</small>{:else if used.includes(m)}<small>Used lately</small>{/if}
      </button>
    {:else}
      <p class="none">No model matches</p>
    {/each}
  </div>
{/snippet}

{#if shell.picker && shell.phone}
  <Sheet title="AI and model" onclose={() => (shell.picker = null)}>
    <div class="in" bind:this={el}>{@render both()}</div>
  </Sheet>
{:else if shell.picker}
  <div class="picker" bind:this={el} {style}>
    {@render both()}
    <p class="foot">{#if typed}Finding “{typed}”{:else}← → harness, ↑ ↓ model, or type to find{/if}</p>
  </div>
{/if}

<style>
  .picker { position: fixed; z-index: 11; display: flex; flex-direction: column; width: 460px; max-width: calc(100vw - 16px); background: var(--raised); border-radius: var(--r2); box-shadow: var(--shadow), 0 0 0 1px var(--edge); padding: 6px; }
  .top { flex: none; }
  .tabs { display: flex; flex-wrap: wrap; gap: 4px; padding-bottom: 6px; }
  .tab { display: inline-flex; align-items: center; gap: 8px; min-height: 36px; max-width: 100%; padding: 0 12px; border-radius: 9px; font-size: 14px; font-weight: 600; color: var(--l2); overflow-wrap: anywhere; }
  .tab .ai-dot { margin: 0; flex: none; }
  .tab[aria-selected='true'] { background: var(--lit); color: var(--l1); box-shadow: inset 0 0 0 1px var(--edge); }
  .tab:disabled { opacity: .4; }
  .models { flex: 0 1 auto; min-height: 0; height: calc(var(--rows) * 36px); overflow-y: auto; overscroll-behavior: contain; }
  .pick { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 36px; padding: 0 12px 0 8px; border-radius: 9px; color: var(--l1); text-align: left; }
  .pick[aria-selected='true'] { background: var(--lamp-soft); }
  @media (hover: hover) and (pointer: fine) { .tab:hover, .pick:hover { background: var(--lit); } .pick[aria-selected='true']:hover { background: var(--lamp-soft); } }
  .mark { width: 20px; flex: none; display: grid; place-items: center; }
  /* The models line up, whatever the accounts are called. */
  b { flex: none; width: var(--name); max-width: 50%; font-weight: 600; overflow-wrap: anywhere; }
  .pick span { overflow-wrap: anywhere; }
  small { margin-left: auto; font-size: 13px; color: var(--l3); text-align: right; overflow-wrap: anywhere; }
  .none, .foot { color: var(--l3); font-size: 13px; }
  .none { padding: 8px 12px; }
  .foot { flex: none; padding: 8px 12px 4px; margin: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .in .top { position: sticky; top: 0; z-index: 1; padding: 0 20px 8px; background: var(--plane); }
  .in .tabs { gap: 8px; }
  .in .tab { min-height: 48px; padding: 0 13px; border-radius: 24px; box-shadow: inset 0 0 0 1px var(--edge); }
  .in .tab[aria-selected='true'] { background: var(--lamp-soft); box-shadow: inset 0 0 0 1px var(--lamp); }
  .in input { width: 100%; height: 48px; margin-top: 4px; padding: 0 16px; border-radius: var(--r2); background: var(--ground); box-shadow: inset 0 0 0 1px var(--edge); color: var(--l1); font-size: 16px; }
  .in .models { height: auto; min-height: calc(var(--rows) * 56px); overflow: visible; }
  .in .pick { min-height: 56px; padding: 0 20px; gap: 12px; border-radius: 0; font-size: 16px; }
  .in .none { padding: 16px 20px; }
</style>
