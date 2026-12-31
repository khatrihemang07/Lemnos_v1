<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { carried } from '../lib/carry';
  import { NOT_SAVED, notSaved } from '../lib/contract';
  import type { ActivityFilter, Client, MenuItem, Profile, RunRow, Step } from '../lib/contract';
  import Detail from './Detail.svelte';
  import { clock, dayName, dur, profileName } from './format';
  import Icon from './Icon.svelte';
  import { type AppEvent, eventsOf, interleave, mergeSteps, outcomeLine } from './logic';
  import Marked from './Marked.svelte';
  import Menu from './Menu.svelte';
  import { menus, pointOf } from './menus.svelte';
  import Screen from './Screen.svelte';
  import Sheet from './Sheet.svelte';
  import type { ActivityEntry, Engine } from '../settings/engine';
  import './activity.css';

  let {
    client,
    engine,
    phone = client.device().kind === 'android',
    toast = () => {},
    openChat,
    now = () => Date.now(),
  }: {
    client: Client;
    /** For app and device events, which the chat contract does not have. */
    engine?: Engine;
    phone?: boolean;
    toast?: (text: string) => void;
    openChat?: (chat: string) => void;
    now?: () => number;
  } = $props();

  type Filter = ActivityFilter | 'app';
  const FILTERS: [Filter, string][] = untrack(() => [
    ['all', 'All'],
    ['files', 'Files changed'],
    ['commands', 'Commands'],
    ['web', 'Web'],
    ['trouble', 'Trouble'],
    ...(engine ? ([['app', 'App and devices']] as [Filter, string][]) : []),
  ]);
  const nameOf = (f: Filter) => FILTERS.find((x) => x[0] === f)?.[1] ?? '';
  const menu = menus(() => client);

  const was = carried('activity', (): { filter: Filter; q: string; searching: boolean; selected: string | null } => ({
    filter,
    q,
    searching,
    selected,
  }));
  let filter = $state<Filter>(was?.filter ?? 'all');
  let q = $state(was?.q ?? '');
  let runs = $state.raw<RunRow[]>([]);
  let counts = $state.raw<Partial<Record<ActivityFilter, number>>>({});
  let more = $state(false);
  let entries = $state.raw<ActivityEntry[]>([]);
  let next = $state<number | null>(null);
  let eventsFailed = $state(false);
  let loaded = $state(false);
  let failed = $state(false);
  /** A phone that never read it says so, rather than that reading failed. */
  let unsaved = $state('');
  let profiles = $state.raw<Profile[]>([]);
  let selected = $state<string | null>(was?.selected ?? null);
  let paged = $state(false);
  let detail = $state.raw<{ run: RunRow; steps: Step[]; answer: string; rev: number; older: boolean } | null>(null);
  let detailFailed = $state(false);
  let opened = $state<Record<string, boolean>>({});
  let all = $state(false);
  let searching = $state(was?.searching ?? false);
  let sheet = $state(false);
  let time = $state(untrack(() => now()));
  let root = $state<HTMLElement>();
  let scroller = $state<HTMLDivElement>();
  let listTop = 0;
  let asked = 0;
  /** Grows with each new filter or search: older pages asked before are not wanted. */
  let narrowing = 0;
  let paging = -1;

  const byId = <T,>(held: T[], page: T[], id: (x: T) => unknown): T[] => [
    ...new Map([...held, ...page].map((x) => [id(x), x])).values(),
  ];

  const events = $derived(eventsOf(entries));
  const shownRuns = $derived(filter === 'app' ? [] : runs);
  const shownEvents = $derived<AppEvent[]>(filter === 'all' || filter === 'app' ? events : []);
  const floor = $derived(filter === 'all' && more ? (runs.at(-1)?.began ?? 0) : 0);
  const groups = $derived(interleave(shownRuns, shownEvents, floor, time));
  const canOlder = $derived(filter === 'app' ? !!next : more || (filter === 'all' && !!next));
  const current = $derived(
    phone
      ? paged ? selected : null
      : (shownRuns.find((r) => r.id === selected)?.id ?? shownRuns[0]?.id ?? null),
  );
  const countOf = (f: Filter) => {
    const apps = `${events.length}${next ? '+' : ''}`;
    if (f === 'app') return apps;
    const n = counts[f];
    if (n === undefined) return '';
    return f === 'all' ? `${n + events.length}${next ? '+' : ''}` : String(n);
  };
  const shown = $derived(detail && detail.run.id === current ? detail : null);

  const asChat = (): ActivityFilter => (filter === 'app' ? 'all' : filter);
  const timeOf = (e: ActivityEntry | undefined) => (e ? new Date(e.at).getTime() : 0);

  /** Events reach back as far as the runs read, so that they sit between them. */
  async function loadEvents(mine: number, reach: number) {
    if (!engine) return;
    const words = q || undefined;
    try {
      let page = await engine.call('activity_page', { words });
      let list = page.entries;
      for (let i = 0; i < 20 && page.next && reach && timeOf(list.at(-1)) > reach; i++) {
        page = await engine.call('activity_page', { words, before: page.next });
        list = [...list, ...page.entries];
      }
      if (mine !== asked) return;
      // Older pages already read stay below the newest.
      const oldest = timeOf(list.at(-1));
      const held = page.next ? entries.filter((e) => timeOf(e) < oldest) : [];
      entries = [...list, ...held];
      if (!held.length) next = page.next;
      eventsFailed = false;
    } catch {
      if (mine === asked) eventsFailed = true;
    }
  }
  async function load() {
    const mine = ++asked;
    let reach = 0;
    try {
      const answer = await client.query('activity', { filter: asChat(), search: q || undefined });
      if (mine !== asked) return;
      // Older pages already read stay below the newest.
      const oldest = answer.runs.at(-1)?.began ?? 0;
      const older = answer.more ? runs.filter((r) => r.began < oldest) : [];
      runs = [...answer.runs, ...older];
      counts = answer.counts;
      if (!older.length) more = answer.more;
      reach = more ? (runs.at(-1)?.began ?? 0) : 0;
      failed = false;
      unsaved = '';
    } catch (e) {
      if (mine !== asked) return;
      failed = true;
      unsaved = e instanceof Error && e.message === NOT_SAVED ? e.message : '';
    }
    await loadEvents(mine, reach);
    if (mine === asked) loaded = true;
  }
  async function older() {
    const mine = narrowing;
    if (paging === mine) return;
    paging = mine;
    try {
      if (filter !== 'app' && more) {
        const before = runs.at(-1)?.began;
        const answer = await client.query('activity', { filter: asChat(), search: q || undefined, before });
        if (mine !== narrowing) return;
        runs = byId(runs, answer.runs, (r) => r.id);
        more = answer.more;
        if (more) await loadEvents(asked, runs.at(-1)?.began ?? 0);
      } else if (engine && next) {
        const page = await engine.call('activity_page', { words: q || undefined, before: next });
        if (mine !== narrowing) return;
        entries = byId(entries, page.entries, (e) => e.id);
        next = page.next;
      }
    } catch {
      if (mine === narrowing) toast('Could not read older activity');
    } finally {
      if (paging === mine) paging = -1;
    }
  }
  async function read(id: string) {
    const held = detail?.run.id === id ? detail : null;
    try {
      let v = await client.query('run', { id, after: held?.rev });
      let steps = v.steps;
      // What did not fit in one answer is asked for at once.
      for (let i = 0; v.more && i < 50; i++) {
        v = await client.query('run', { id, after: v.rev });
        steps = mergeSteps(steps, v.steps);
      }
      if (current !== id) return;
      const now = detail?.run.id === id ? detail : null;
      detail = { run: v.run, answer: v.answer, rev: v.rev, steps: mergeSteps(now?.steps ?? [], steps), older: now ? now.older : v.older };
      detailFailed = false;
    } catch {
      if (current === id) detailFailed = true;
    }
  }
  /** One page of earlier steps, put above those shown. */
  async function earlier(): Promise<boolean> {
    const held = detail;
    const before = held?.older ? held.steps[0]?.id : undefined;
    if (!held || !before) return false;
    try {
      const v = await client.query('run', { id: held.run.id, before });
      if (detail?.run.id !== held.run.id) return false;
      detail = { ...detail, steps: mergeSteps(v.steps, detail.steps), older: v.older };
      return detail.older;
    } catch {
      toast('Could not read earlier steps');
      return false;
    }
  }
  async function allEarlier() {
    for (let i = 0; i < 100 && (await earlier()); i++);
  }
  const asked_whole = new Set<string>();
  /** A step whose words were cut, read whole. */
  async function whole(id: string): Promise<Step | undefined> {
    if (asked_whole.has(id)) return;
    asked_whole.add(id);
    try {
      const full = await client.query('step', { id });
      if (detail) detail = { ...detail, steps: detail.steps.map((s) => (s.id === id ? full : s)) };
      return full;
    } catch {
      return undefined;
    } finally {
      asked_whole.delete(id);
    }
  }
  function narrow(to: { filter?: Filter; q?: string }) {
    filter = to.filter ?? filter;
    q = to.q ?? q;
    narrowing += 1;
    opened = {};
    runs = [];
    entries = [];
    next = null;
    loaded = false;
    void load();
  }

  $effect(() => {
    const id = current;
    untrack(() => {
      opened = {};
      detailFailed = false;
      if (id) void read(id);
    });
  });

  onMount(() => {
    void load();
    void client.profiles().then((p) => (profiles = p), () => {});
    const stop = client.onChange(() => {
      time = now();
      void load();
      if (current) void read(current);
    });
    return stop;
  });

  const nameFor = (r: RunRow) => profileName(profiles, r.profile, r.harness);
  const items = () => [...(root?.querySelectorAll<HTMLElement>('.ac-item') ?? [])];
  const rows = () => [...(root?.querySelectorAll<HTMLElement>('.ac-detail button.ac-file, .ac-detail button.ac-row') ?? [])];

  async function openRun(id: string) {
    selected = id;
    if (!phone) return;
    listTop = scroller?.scrollTop ?? 0;
    paged = true;
    await tick();
    if (scroller) scroller.scrollTop = 0;
    root?.querySelector<HTMLElement>('[data-k="back"]')?.focus({ preventScroll: true });
  }
  async function back() {
    paged = false;
    await tick();
    if (scroller) scroller.scrollTop = listTop;
    root?.querySelector<HTMLElement>(`[data-run="${selected}"]`)?.focus({ preventScroll: true });
  }

  function copy(text: string, done = 'Command copied', not = 'Could not copy the command') {
    Promise.resolve(navigator.clipboard?.writeText(text) ?? Promise.reject()).then(
      () => toast(done),
      () => toast(not),
    );
  }

  function filterMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu.show(
      FILTERS.map(([id, label]) => ({ label, key: countOf(id), check: filter === id, run: () => narrow({ filter: id }) })),
      r.left,
      r.bottom + 8,
      !e.detail,
    );
  }

  function context(e: MouseEvent) {
    if (phone || (e.target as Element).closest('input,textarea')) return;
    const t = e.target as Element;
    const task = t.closest<HTMLElement>('[data-run]');
    const step = t.closest<HTMLElement>('button[data-step], button[data-file]');
    let list: MenuItem[] | null = null;
    const run = task && runs.find((r) => r.id === task.dataset.run);
    if (run) {
      list = [
        { label: 'Open', key: '⏎', run: () => void openRun(run.id) },
        ...(openChat ? [{ label: 'Open chat', run: () => openChat(run.chat) }] : []),
        { label: 'Copy title', run: () => copy(run.title, 'Copied', 'Could not copy') },
      ];
    } else if (step) {
      const s = shown?.steps.find((x) => x.id === step.dataset.step);
      const path = step.dataset.file;
      list = [{ label: step.getAttribute('aria-expanded') === 'true' ? 'Close' : 'Open', key: '⏎', run: () => step.click() }];
      // What was cut is read whole before it is copied.
      const full = async () => (s!.cut ? ((await whole(s!.id)) ?? s!) : s!);
      if (s?.command) list.push({ label: 'Copy command', run: async () => copy((await full()).command!) });
      if (s?.output) list.push({ label: 'Copy output', run: async () => copy((await full()).output!, 'Output copied', 'Could not copy the output') });
      if (path) list.push({ label: 'Copy name', run: () => copy(path, 'Copied', 'Could not copy') });
    }
    if (!list) return;
    e.preventDefault();
    const at = pointOf(e, task ?? step!);
    menu.show(list, at.x, at.y, at.keyboard);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && phone && paged) {
      e.stopPropagation();
      return void back();
    }
    if (phone || !/^Arrow/.test(e.key) || e.metaKey || e.altKey || e.ctrlKey) return;
    const a = document.activeElement as HTMLElement;
    const up = e.key === 'ArrowUp';
    const down = e.key === 'ArrowDown';
    let to: HTMLElement | undefined;
    if (a.matches('input')) {
      if (down) to = items()[0];
    } else if (a.matches('.ac-item')) {
      if (up || down) {
        const list = items();
        to = list[list.indexOf(a) + (down ? 1 : -1)] ?? a;
        selected = to.dataset.run ?? selected;
      } else if (e.key === 'ArrowRight') to = rows()[0];
    } else if (a.matches('.ac-row, .ac-file')) {
      const list = rows();
      if (up || down) to = list[list.indexOf(a) + (down ? 1 : -1)] ?? a;
      else if (e.key === 'ArrowLeft') to = items().find((i) => i.getAttribute('aria-current') === 'true');
    }
    if (to) {
      e.preventDefault();
      e.stopPropagation();
      to.focus();
      to.scrollIntoView({ block: 'nearest' });
    }
  }
</script>

{#snippet list()}
  {#if (filter === 'app' ? eventsFailed : failed) && !groups.length}
    <div class="ac-empty"><p role="alert">{unsaved || (filter === 'app' ? 'Could not read app and device events.' : 'Could not read activity.')}</p><button class="ac-btn" onclick={() => load()}>Try again</button></div>
  {:else if !groups.length && loaded && !canOlder}
    {#if q || filter !== 'all'}
      <div class="ac-empty"><p>Nothing matches.</p><button class="ac-btn" onclick={() => narrow({ q: '', filter: 'all' })}>Clear search and filters</button></div>
    {:else}
      <p class="ac-empty">Nothing has happened yet. Tasks show here as soon as one starts.</p>
    {/if}
  {:else}
    {#each groups as g (g.day)}
      <h2 class="ac-day">{g.day}</h2>
      {#each g.items as item (item.run ? item.run.id : `e${item.event.id}`)}
        {#if item.event}
          {@const e = item.event}
          <div class="ac-event" class:ac-need={e.state === 'failed'}><Icon name="other" /><span>{clock(e.time)} <Marked text={e.title} {q} />{#if e.detail}, <Marked text={e.detail} {q} />{/if}{e.count > 1 ? `, ${e.count} times` : ''}</span></div>
        {:else}
        {@const r = item.run}
        {@const out = outcomeLine(r)}
        <button class="ac-item" data-run={r.id} aria-current={phone ? undefined : r.id === current} onclick={() => openRun(r.id)}>
          <b><Marked text={r.title} {q} /></b>
          {#if phone}
            <span class="ac-when">{clock(r.began)}</span>
          {:else}
            <small><Marked text={nameFor(r)} {q} />, {clock(r.began)}{r.ended ? `, ${dur(r.ended - r.began)}` : ''}</small>
          {/if}
          <small class="ac-out" class:ac-need={out.tone === 'need'} class:ac-live={out.tone === 'live'}>{out.text}</small>
        </button>
        {/if}
      {/each}
    {/each}
    {#if canOlder}<button class="ac-btn ac-more" onclick={older}>Show older</button>{/if}
  {/if}
{/snippet}

{#snippet one()}
  {#if shown}
    <Detail run={shown.run} steps={shown.steps} answer={shown.answer} profile={nameFor(shown.run)} {phone} filter={asChat()} {q} now={time} {opened} bind:all oncopy={async (s) => copy((s.cut ? ((await whole(s.id)) ?? s) : s).command!)} older={shown.older} onolder={earlier} onall={allEarlier} onwhole={(id) => void whole(id)} />
  {:else if detailFailed && current}
    <div class="ac-empty"><p role="alert">{client.device().away ? notSaved(client.device()) : 'Could not read this task.'}</p><button class="ac-btn" onclick={() => read(current!)}>Try again</button></div>
  {:else if !current && loaded}
    <p class="ac-empty">{filter === 'app' ? 'App and device events are listed on the left.' : 'No task to show.'}</p>
  {/if}
{/snippet}

<Screen title="Activity" {phone} inner={!phone} bar={!paged} bind:el={scroller}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ac-root {phone ? 'ac-phone' : 'ac-mac'}" bind:this={root} {onkeydown} oncontextmenu={context}>
    <div class="ac-top" hidden={phone && paged}>
      <h1>Activity</h1>
      {#if phone}
        <button class="ac-icon" style="position:absolute;right:20px;top:18px" aria-label={searching ? 'Close search' : 'Search'} aria-expanded={searching} onclick={async () => { searching = !searching; if (!searching) return q && narrow({ q: '' }); await tick(); root?.querySelector('input')?.focus(); }}><Icon name={searching ? 'close' : 'search'} /></button>
        <button class="ac-icon" style="position:absolute;right:76px;top:18px" aria-label="Filter" aria-haspopup="dialog" onclick={() => (sheet = true)}><Icon name="filter" /></button>
      {:else}
        <div class="ac-h ac-name">{#if shown}<h2 title={shown.run.title}><Marked text={shown.run.title} {q} /></h2>{/if}</div>
        <label class="ac-search"><Icon name="search" /><input type="search" aria-label="Search activity" placeholder="Search titles, commands, files" value={q} oninput={(e) => narrow({ q: e.currentTarget.value.trim() })} /></label>
      {/if}
    </div>
    {#if phone}
      <label class="ac-search" hidden={paged || !searching}><Icon name="search" /><input type="search" aria-label="Search activity" placeholder="Search titles, commands, files" value={q} oninput={(e) => narrow({ q: e.currentTarget.value.trim() })} /></label>
      <div class="ac-chips" role="group" aria-label="Filter" hidden={paged}>{#if filter !== 'all'}<button class="ac-chip" aria-label="Remove filter" onclick={() => narrow({ filter: 'all' })}>{nameOf(filter)}<span>×</span></button>{/if}</div>
    {:else}
      <div class="ac-chips" role="group" aria-label="Filter">
        {#if filter !== 'all'}<button class="ac-chip" aria-pressed="true" aria-label="Remove filter: {nameOf(filter)}" onclick={() => narrow({ filter: 'all' })}>{nameOf(filter)}<Icon name="close" /></button>{/if}
        <button class="ac-btn" aria-haspopup="menu" onclick={filterMenu}>Filter</button>
      </div>
    {/if}
    <div class="ac-body">
      {#if !phone}
        <nav class="ac-list" aria-label="Tasks">{@render list()}</nav>
        <main class="ac-detail">{#key current}{@render one()}{/key}</main>
      {:else if paged}
        <div class="ac-head"><button class="ac-icon" data-k="back" aria-label="Back" onclick={back}><Icon name="back" /></button><b>{shown?.run.title ?? ''}</b></div>
        <div class="ac-detail">{@render one()}</div>
      {:else}
        <div class="ac-list">{@render list()}</div>
      {/if}
    </div>
  </div>
</Screen>

{#if menu.open}<Menu {...menu.open} onclose={menu.close} />{/if}
{#if sheet}
  <Sheet title="Filter" {phone} onclose={() => (sheet = false)}>
    {#each FILTERS as [id, label] (id)}
      <button class="ac-pick" onclick={() => { sheet = false; narrow({ filter: id }); }}><span>{label}{filter === id ? ', shown now' : ''}</span><span>{countOf(id)}</span></button>
    {/each}
  </Sheet>
{/if}

<style>
  .ac-pick { display: flex; justify-content: space-between; width: 100%; min-height: 56px; align-items: center; font-size: 16px; color: var(--l1); }
</style>
