<!-- Three questions, each answered in its heading: what it cost, which AI, what went wrong. -->
<script lang="ts">
  import { NOT_SAVED } from '../lib/contract';
  import { modelName } from '../lib/models';
  import { onMount, untrack } from 'svelte';
  import { cost, dayName, dur, HARNESS_NAMES, plural, profileName, usd } from '../activity/format';
  import { OUTCOMES } from '../activity/logic';
  import Screen from '../activity/Screen.svelte';
  import Sheet from '../activity/Sheet.svelte';
  import type { Client, Harness, Profile, RunRow } from '../lib/contract';
  import Chart from './Chart.svelte';
  import { adviceHead, average, byDays, COLOR, compare, costHead, dayLabel, dayTime, ORDER, spent, troubleHead } from './logic';
  import { type Analysis, readAnalysis } from './types';
  import './analysis.css';

  let {
    client,
    phone = client.device().kind === 'android',
    now = () => Date.now(),
  }: { client: Client; phone?: boolean; now?: () => number } = $props();

  let profiles = $state.raw<Profile[]>([]);
  const nameFor = (r: { profile: string; harness: Harness }) => profileName(profiles, r.profile, r.harness);
  let days = $state<7 | 30>(7);
  let harness = $state<Harness | ''>('');
  let day = $state<string | null>(null);
  let table = $state(false);
  let data = $state.raw<Analysis | null>(null);
  let failed = $state(false);
  let unsaved = $state('');
  let open = $state<Record<string, boolean>>({});
  let latest = $state<Record<string, RunRow>>({});
  let sheet = $state.raw<RunRow | null>(null);
  let choosing = $state(false);
  let ownSeen = $state(false);
  let time = $state(untrack(() => now()));
  let asked = 0;

  const ais = $derived(ORDER.filter((h) => h !== 'address' || ownSeen));
  const period = $derived(data ? byDays(data.days, days, time) : []);
  const picked = $derived(period.find((d) => d.day === day));
  const runs = $derived(period.reduce((a, d) => a + d.runs, 0));
  const rows = $derived([...(data?.harnesses ?? [])].filter((h) => h.runs).sort((a, b) => ORDER.indexOf(a.harness) - ORDER.indexOf(b.harness)).map((h) => ({ ...h, name: nameFor(h) })));
  const columns = $derived(harness ? [harness] : ais);
  const mean = $derived(average(period));
  /** Tasks ran and none said what it cost: there is nothing to draw. */
  const costless = $derived(runs > 0 && mean === undefined);
  const longest = $derived(data?.longest ?? []);
  const took = (r: RunRow) => (r.ended ? r.ended - r.began : Math.max(1000, time - r.began));
  const most = $derived(Math.max(1, ...longest.map(took)));

  async function load() {
    void client.profiles().then((p) => (profiles = p), () => {});
    const mine = ++asked;
    try {
      const answer = await readAnalysis(client, { days, harness: harness || undefined, day: day ?? undefined });
      if (mine !== asked) return;
      data = answer;
      failed = false;
      unsaved = '';
      if (answer.harnesses.some((h) => h.harness === 'address')) ownSeen = true;
    } catch (e) {
      if (mine !== asked) return;
      failed = true;
      unsaved = e instanceof Error && e.message === NOT_SAVED ? e.message : '';
    }
  }
  function choose(next: { days?: 7 | 30; harness?: Harness | '' }) {
    days = next.days ?? days;
    harness = next.harness ?? harness;
    if (next.days) day = null;
    void load();
  }
  function pick(next: string | null) {
    if (next === day) return;
    day = next;
    void load();
  }
  async function expand(reason: string, id: string) {
    open[reason] = !open[reason];
    if (!open[reason] || latest[id]) return;
    try {
      latest[id] = (await client.query('run', { id })).run;
    } catch {
      open[reason] = false;
    }
  }

  const facts = (r: RunRow): [string, string][] => [
    ['AI', `${nameFor(r)}${r.model ? `, ${modelName(r.model)}` : ''}`],
    ['Day', dayName(r.began, time)],
    ['Time', dur(took(r))],
    ['Cost', cost(r.usage?.usd, !!r.usage?.estimated)],
    ...(r.files.length ? ([['Files changed', String(r.files.length)]] as [string, string][]) : []),
    ['Outcome', OUTCOMES[r.outcome]],
    ...(r.outcome === 'done' || r.outcome === 'working' ? [] : ([['Reason', r.reason || 'No reason given']] as [string, string][])),
    ...(r.blocked ? ([['Blocked steps', String(r.blocked)]] as [string, string][]) : []),
  ];

  onMount(() => {
    void load();
    return client.onChange(() => {
      time = now();
      void load();
    });
  });
</script>

{#snippet key(h: Harness)}<i class="an-key" style="background:var({COLOR[h]})" aria-hidden="true"></i>{/snippet}

{#snippet runButton(r: RunRow)}
  <button class="an-task an-press" onclick={() => (sheet = r)}>
    <span>{r.title}</span><span class="an-sub">{@render key(r.harness)}{nameFor(r)}, {dayName(r.began, time)}</span>
  </button>
{/snippet}

<Screen title="Analysis" {phone}>
  <div class="an {phone ? 'an-phone' : 'an-phone-no'}">
    <div class="an-top">
      <h1>Analysis</h1>
      <div class="an-controls">
        <div class="an-seg" role="group" aria-label="Period">
          {#each [7, 30] as const as d}<button aria-pressed={days === d} onclick={() => choose({ days: d })}>{d} days</button>{/each}
        </div>
        {#if phone}
          <button class="an-btn" aria-haspopup="dialog" onclick={() => (choosing = true)}>{harness ? HARNESS_NAMES[harness] : 'All AIs'}</button>
        {:else}
          <div class="an-seg" role="group" aria-label="AI">
            <button aria-pressed={!harness} onclick={() => choose({ harness: '' })}>All</button>
            {#each ais as h (h)}<button aria-pressed={harness === h} onclick={() => choose({ harness: h })}>{HARNESS_NAMES[h]}</button>{/each}
          </div>
        {/if}
      </div>
    </div>
    {#if !data}
      <section class="an-sec">
        {#if failed}
          <p class="an-failed" role="alert">{unsaved || 'Could not read analysis.'}</p>
          <button class="an-btn" onclick={load}>Try again</button>
        {:else}
          <p class="an-sub" role="status">Reading</p>
        {/if}
      </section>
    {:else}
      {#if failed}<p class="an-failed" role="alert">Could not refresh. <button class="an-btn" onclick={load}>Try again</button></p>{/if}
      <section class="an-sec">
        <h2 aria-live="polite">{costHead(data, days, harness || undefined, picked, time)}</h2>
        <div class="an-line">
          {#if picked}
            <p>{dayLabel(picked, data.estimated, time)}</p>
            <button class="an-btn" onclick={() => pick(null)}>Show all days</button>
          {:else}
            <p class="an-sub">{runs ? `${plural(runs, 'task')}. ${phone ? 'Press or drag' : 'Press'} a day to see only that day.` : 'No tasks in this period.'}{data.unpriced ? ` ${plural(data.unpriced, 'task')} gave no cost.` : ''}</p>
          {/if}
        </div>
        {#if costless}
          <p class="an-empty">Cost not given</p>
          <ul class="an-counts" aria-label="Tasks a day">
            {#each [...period].reverse().filter((d) => d.runs) as d (d.day)}
              <li><button class="an-btn" aria-pressed={day === d.day} onclick={() => pick(day === d.day ? null : d.day)}>{dayName(dayTime(d.day), time)}: {plural(d.runs, 'task')}</button></li>
            {/each}
          </ul>
        {:else}
          <Chart days={period} picked={day} {phone} estimated={data.estimated} now={time} onpick={pick} />
        {/if}
        <div class="an-legend">
          {#if !costless}{#each columns as h (h)}<span>{@render key(h)}{HARNESS_NAMES[h]}</span>{/each}{/if}
          {#if runs && !costless}<span><i class="an-dash" aria-hidden="true"></i>{mean === undefined ? 'Cost not given' : `Average ${data.estimated ? 'about ' : ''}${usd(mean)} a day`}</span>{/if}
          <button class="an-btn" aria-expanded={table} onclick={() => (table = !table)}>{table ? 'Hide table' : 'Show as table'}</button>
        </div>
        {#if table}
          <div class="an-tablewrap">
            <table>
              <thead><tr><th scope="col">Day</th>{#each columns as h (h)}<th scope="col">{HARNESS_NAMES[h]}</th>{/each}{#if !harness}<th scope="col">Total</th>{/if}<th scope="col">Tasks</th></tr></thead>
              <tbody>
                {#each [...period].reverse() as d (d.day)}
                  <tr><th scope="row">{dayName(dayTime(d.day), time)}</th>{#each columns as h (h)}<td>{spent(d, h)}</td>{/each}{#if !harness}<td>{spent(d)}</td>{/if}<td>{d.runs}</td></tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if data.estimated}<p class="an-sub an-note">Some costs are estimates.</p>{/if}
        {/if}
      </section>
      <div class="an-split">
        <section class="an-sec" data-s="which">
          <h2>{adviceHead(rows)}</h2>
          {#if rows.length}
            <div class="an-compare" style="--n:{rows.length > 3 ? 2 : rows.length}">
              {#each compare(rows, data.estimated) as a (a.harness + ' ' + a.profile)}
                <div class="an-ai">
                  <h3>{@render key(a.harness)}{a.name}</h3>
                  <dl>
                    {#each a.metrics as m (m.name)}
                      <div class="an-m">
                        <dt>{m.name}</dt>
                        <dd><span class="an-val">{m.value}</span>{#if m.best} <em>best</em>{/if}{#if m.bar !== undefined}<span class="an-bar" aria-hidden="true"><i style="width:{m.bar}%;background:var({COLOR[a.harness]})"></i></span>{/if}</dd>
                      </div>
                    {/each}
                  </dl>
                  {#if a.few}<p class="an-sub">Too few tasks to judge</p>{/if}
                </div>
              {/each}
            </div>
          {:else}
            <p class="an-empty">No tasks in this choice.</p>
          {/if}
        </section>
        <section class="an-sec" data-s="wrong">
          <h2>{troubleHead(data)}</h2>
          {#if data.failures.length}
            <ul class="an-reasons">
              {#each data.failures as f (f.reason)}
                <li>
                    <button class="an-reason an-press" aria-expanded={!!open[f.reason]} onclick={() => expand(f.reason, f.last)}>
                      <span class="an-chev" aria-hidden="true"><svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M8 5l5 5-5 5" /></svg></span>
                      <span class="an-rtext"><span class="an-name">{f.reason}</span><span class="an-sub">{#each ORDER.filter((h) => f.byHarness[h]) as h, i (h)}{#if i}<span class="an-sp"></span>{/if}{@render key(h)}{HARNESS_NAMES[h]} {f.byHarness[h]}{/each}</span></span>
                      <b>{plural(f.runs, 'task')}</b>
                    </button>
                    <ul class="an-sublist" hidden={!open[f.reason]}>
                      {#if latest[f.last]}<li><span class="an-sub">The latest</span>{@render runButton(latest[f.last]!)}</li>{/if}
                    </ul>
                </li>
              {/each}
            </ul>
          {/if}
          {#if longest.length}
            <h3 class="an-h3">Longest tasks</h3>
            <ul>
              {#each longest as r (r.id)}
                <li>
                  <button class="an-long an-press" onclick={() => (sheet = r)}>
                    <span class="an-ltop"><span>{r.title}</span><b>{dur(took(r))}</b></span>
                    <span class="an-bar" aria-hidden="true"><i style="width:{(took(r) / most) * 100}%;background:var({COLOR[r.harness]})"></i></span>
                    <span class="an-sub">{nameFor(r)}, {dayName(r.began, time)}{r.outcome === 'done' ? '' : `, ${OUTCOMES[r.outcome].toLowerCase()}`}</span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </section>
      </div>
    {/if}
  </div>
</Screen>

{#if sheet}
  <Sheet title={sheet.title} {phone} onclose={() => (sheet = null)}>
    <dl class="an-detail">{#each facts(sheet) as [k, v]}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}</dl>
  </Sheet>
{/if}
{#if choosing}
  <Sheet title="Which AI" {phone} onclose={() => (choosing = false)}>
    {#each ['', ...ais] as const as h (h)}
      <button class="an-pick" onclick={() => { choosing = false; choose({ harness: h as Harness | '' }); }}>{h ? HARNESS_NAMES[h as Harness] : 'All AIs'}{h === harness ? ', shown now' : ''}</button>
    {/each}
  </Sheet>
{/if}

