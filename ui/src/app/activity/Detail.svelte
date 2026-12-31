<!-- One run: what was asked, what went wrong, the files it named, every step it reported. -->
<script lang="ts">
  import { tick } from 'svelte';
  import type { ActivityFilter, RunRow, Step } from '../lib/contract';
  import Diff from './Diff.svelte';
  import { clock, cost, dayName, dur, num, plural } from './format';
  import Icon from './Icon.svelte';
  import { filesOf, findings, has, hay, outcomeLine, timeline, tookMs } from './logic';
  import Marked from './Marked.svelte';

  let {
    run,
    steps,
    answer,
    profile,
    phone,
    filter,
    q,
    now,
    opened,
    all = $bindable(),
    oncopy,
    older,
    onolder,
    onall,
    onwhole,
  }: {
    run: RunRow;
    steps: Step[];
    answer: string;
    profile: string;
    phone: boolean;
    filter: ActivityFilter;
    q: string;
    now: number;
    /** What the user opened or closed, kept by the page. */
    opened: Record<string, boolean>;
    all: boolean;
    oncopy: (step: Step) => void;
    /** There are steps before those held. */
    older: boolean;
    onolder: () => void;
    /** Reads every earlier step. */
    onall: () => Promise<void>;
    /** A step shown is cut: read it whole. */
    onwhole: (id: string) => void;
  } = $props();

  const KIND = { think: 'Thinking', read: 'Read', change: 'Change', run: 'Command', web: 'Web', helper: 'Helper', plan: 'Plan', other: 'Step' };
  const narrowed = $derived(filter !== 'all' || !!q);
  const found = $derived(findings(run, steps));
  // Only of a run whose every step is here: an earlier one may have failed or been blocked.
  const clean = $derived(run.outcome === 'done' && !older && !run.blocked && !found.length);
  const files = $derived(filesOf(run, steps));
  const items = $derived(timeline(steps, { filter, q, all }));
  const said = $derived(!!answer && (!narrowed || (filter === 'all' && has([answer], q))));
  let list = $state<HTMLElement>();

  const took = $derived(dur((run.ended ?? now) - run.began));
  const facts = $derived.by(() => {
    const u = run.usage;
    const read = u ? u.input + u.cacheRead + u.cacheWrite : 0;
    return [
      { name: 'Outcome', value: outcomeLine(run).text },
      { name: 'Started', value: `${dayName(run.began, now)} ${clock(run.began)}` },
      { name: 'Took', value: took },
      { name: 'Cost', value: cost(u?.usd, !!u?.estimated) },
      { name: 'Tokens read', value: u ? num(read) : 'not given', small: read ? `${Math.round((u!.cacheRead / read) * 100)}% from memory` : '' },
      { name: 'Tokens written', value: u ? num(u.output) : 'not given' },
    ];
  });

  const isOpen = (key: string, auto = false) => opened[key] ?? auto;
  const toggle = (key: string, auto = false) => (opened[key] = !isOpen(key, auto));
  const hasBody = (s: Step) =>
    !!(s.reason || s.command || s.thinking || s.output || s.files?.some((f) => f.diff) || s.links?.length || s.exitCode !== undefined || s.trimmed);
  const autoOpen = (s: Step) =>
    narrowed && (filter !== 'all' || has(hay(s).filter((v) => v !== s.label), q));
  const titleOf = (s: Step) =>
    s.kind === 'think' ? (tookMs(s) > 1000 ? `Thinking, ${dur(tookMs(s))}` : 'Thinking') : s.label;
  const since = (s: Step) => `+${dur(s.began - run.began)}`;
  const safe = (url: string) => /^https?:\/\//i.test(url);
  const want = (s: Step) => () => {
    if (s.cut) onwhole(s.id);
  };
  const openAll = async (open: boolean) => {
    if (open) {
      await onall();
      await tick();
    }
    for (const b of list?.querySelectorAll<HTMLElement>('[data-open]') ?? [])
      opened[b.dataset.open!] = open;
  };
</script>

{#snippet factList()}
  <dl class="ac-facts">
    {#each facts as f (f.name)}
      <div><dt>{f.name}</dt><dd>{f.value}{#if f.small}<br /><small class="ac-sub">{f.small}</small>{/if}</dd></div>
    {/each}
  </dl>
{/snippet}

{#snippet body(s: Step)}
  {#if s.cut}<p class="ac-sub" {@attach want(s)}>Reading the rest</p>{/if}
  {#if s.reason}
    <h4>{s.state === 'blocked' ? 'Why it was blocked' : s.state === 'failed' ? 'Why it failed' : 'Note'}</h4>
    <p class:ac-need={s.state === 'blocked' || s.state === 'failed'}><Marked text={s.reason} {q} /></p>
  {/if}
  {#if s.command}
    <h4>{s.kind === 'web' ? 'Searched for' : 'Command'}</h4>
    <div class="ac-cmd">
      <pre><Marked text={s.command} {q} /></pre>
      {#if s.kind !== 'web'}<button class="ac-btn" onclick={() => oncopy(s)}>Copy</button>{/if}
    </div>
  {/if}
  {#if s.thinking}<h4>In its own words</h4><pre><Marked text={s.thinking} {q} /></pre>{/if}
  {#each s.files ?? [] as f}
    {#if f.diff}<h4>What changed{(s.files?.length ?? 0) > 1 ? ` in ${f.path}` : ''}</h4><Diff diff={f.diff} {q} />{/if}
  {/each}
  {#if s.output}<h4>Output</h4><pre><Marked text={s.output} {q} /></pre>{/if}
  {#if s.trimmed}<p class="ac-sub">Its output was removed by your keeping setting.</p>{/if}
  {#if s.links?.length}
    <h4>Links</h4>
    {#each s.links as l}
      {#if safe(l.url)}
        <a href={l.url} target="_blank" rel="noopener noreferrer"><Marked text={l.title} {q} /><br /><small><Marked text={l.url} {q} /></small></a>
      {:else}
        <p><Marked text={l.title} {q} /> <Marked text={l.url} {q} /></p>
      {/if}
    {/each}
  {/if}
  {#if s.exitCode !== undefined}<p>Exit code {s.exitCode}</p>{/if}
{/snippet}

{#snippet line(s: Step, helped: boolean)}
  <span class="ac-time">{since(s)}</span><span class="ac-kind"><Icon name={s.kind} />{KIND[s.kind]}</span><span class="ac-grow" class:ac-title={s.kind !== 'think'}><Marked text={titleOf(s)} {q} />{#if s.state === 'blocked' || s.state === 'failed'}<span class="ac-tag">{s.state === 'blocked' ? 'Blocked' : 'Failed'}</span>{:else if s.state === 'working'}<span class="ac-tag ac-live">Working</span>{/if}{#if helped}<small class="ac-sub">{' by the helper'}</small>{/if}</span><span class="ac-dur">{s.kind !== 'think' && tookMs(s) > 0 ? dur(tookMs(s)) : ''}</span>
{/snippet}

{#snippet stepRow(s: Step, helped: boolean)}
  {#if hasBody(s)}
    {@const open = isOpen(s.id, autoOpen(s))}
    <div class:ac-helper={helped}>
      <button class="ac-row" data-open={s.id} data-step={s.id} aria-expanded={open} onclick={() => toggle(s.id, autoOpen(s))}>
        {@render line(s, helped)}<span class="ac-chev"><Icon name="chev" /></span>
      </button>
      <div class="ac-pane" hidden={!open}>{#if open}{@render body(s)}{/if}</div>
    </div>
  {:else}
    <div class="ac-quiet" class:ac-helper={helped}>{@render line(s, helped)}</div>
  {/if}
{/snippet}

<div class="ac-col">
  <header class="ac-h">
    {#if phone}<h2><Marked text={run.title} {q} /></h2>{/if}
    <p class="ac-sub"><Marked text={profile} {q} />, {run.model || 'model not given'}</p>
    <p class="ac-ask"><span class="ac-sub">{'You asked: '}</span><Marked text={run.ask} {q} /></p>
    {#if found.length || clean}
      <section class="ac-sec">
        <h3>Worth knowing</h3>
        <ul class="ac-notes">
          {#each found as n}
            <li class="ac-{n.level}"><Icon name={n.level} /><strong>{n.word}</strong><span><Marked text={n.text} {q} /></span></li>
          {:else}
            <li>Every step it reported went through.</li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if !phone}{@render factList()}{/if}
  </header>
  {#if files.length}
    <section class="ac-sec">
      <h3>Files it changed</h3>
      {#each files as f (f.path)}
        {@const key = `f:${f.path}`}
        {@const auto = filter === 'files' || (!!q && has([f.path, ...f.diffs], q))}
        {#if f.diffs.length || f.trimmed}
          {@const open = isOpen(key, auto)}
          <div>
            <button class="ac-file" data-file={f.path} aria-expanded={open} onclick={() => toggle(key, auto)}>
              <span class="ac-chev"><Icon name="chev" /></span><span class="ac-grow"><b><Marked text={f.path} {q} /></b></span>
              {#if f.added !== undefined}<span class="ac-good">+{f.added}</span>{/if}
              {#if f.removed !== undefined}<span class="ac-need">-{f.removed}</span>{/if}
            </button>
            <div class="ac-pane" hidden={!open}>
              {#if open}
                {#each steps.filter((s) => s.cut && s.files?.some((x) => x.path === f.path)) as s (s.id)}<p class="ac-sub" {@attach want(s)}>Reading the rest</p>{/each}
                {#each f.diffs as d}<Diff diff={d} {q} />{/each}
                {#if f.trimmed}<p class="ac-sub">The change was removed by your keeping setting.</p>{/if}
              {/if}
            </div>
          </div>
        {:else}
          <div class="ac-file">
            <span class="ac-grow"><b><Marked text={f.path} {q} /></b></span>
            {#if f.added !== undefined}<span class="ac-good">+{f.added}</span>{/if}
            {#if f.removed !== undefined}<span class="ac-need">-{f.removed}</span>{/if}
          </div>
        {/if}
      {/each}
    </section>
  {/if}
</div>
<section class="ac-sec" bind:this={list}>
  <div class="ac-bar">
    <h3>Every step</h3>
    <button class="ac-btn" aria-pressed={!all} onclick={() => (all = false)}>Main steps</button>
    <button class="ac-btn" aria-pressed={all} onclick={() => (all = true)}>Everything</button>
    <button class="ac-btn" onclick={() => openAll(true)}>Open all</button>
    <button class="ac-btn" onclick={() => openAll(false)}>Close all</button>
  </div>
  {#if narrowed}<p class="ac-sub">Showing only the steps that match.</p>{/if}
  {#if older}<button class="ac-btn ac-more" onclick={onolder}>Show earlier steps</button>{/if}
  {#each items as item (item.key)}
    {#if item.type === 'step'}
      {@render stepRow(item.step, item.helped)}
    {:else}
      {@const open = isOpen(item.key)}
      <div class:ac-helper={item.helped}>
        <button class="ac-row ac-fold" data-open={item.key} aria-expanded={open} onclick={() => toggle(item.key)}>
          <span class="ac-time"></span><span class="ac-grow">{item.ms >= 100 ? `Thought for ${dur(item.ms)}` : 'Thought about it'}</span><span class="ac-chev"><Icon name="chev" /></span>
        </button>
        <div class="ac-pane" hidden={!open}>
          {#if open}
            {#each item.steps as s (s.id)}
              <p class="ac-sub">{since(s)}, {titleOf(s)}</p>
              {@render body(s)}
            {/each}
          {/if}
        </div>
      </div>
    {/if}
  {/each}
  {#if said}
    {@const open = isOpen('said', !!q)}
    <div>
      <button class="ac-row" data-open="said" aria-expanded={open} onclick={() => toggle('said', !!q)}>
        <span class="ac-time"></span><span class="ac-kind"><Icon name="said" />Said</span><span class="ac-grow ac-title ac-said"><Marked text={answer.replace(/[`*#]/g, '').split('\n')[0] ?? ''} {q} /></span><span class="ac-dur"></span><span class="ac-chev"><Icon name="chev" /></span>
      </button>
      <div class="ac-pane" hidden={!open}>{#if open}<h4>In its own words</h4><p class="ac-words"><Marked text={answer} {q} /></p>{/if}</div>
    </div>
  {/if}
  {#if !items.length && !said}
    <p class="ac-empty">{narrowed ? 'No steps match. The match is in the title or files above.' : run.outcome === 'working' ? 'No steps yet.' : `${plural(0, 'step')} reported.`}</p>
  {/if}
</section>
{#if phone}{@render factList()}{/if}

<style>
  .ac-words { white-space: pre-wrap; }
</style>
