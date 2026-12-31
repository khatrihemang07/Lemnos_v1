import { dayName, dur, HARNESS_NAMES, num, plural, usd } from '../activity/format';
import type { Harness } from '../lib/contract';
import type { Analysis, Day } from './types';

export type { Day };

/** One account, under its own name. */
export type Row = Analysis['harnesses'][number] & { name: string };

export const ORDER: Harness[] = ['claude', 'codex', 'commandCode', 'address'];
export const COLOR: Record<Harness, string> = {
  claude: '--claude',
  codex: '--codex',
  commandCode: '--command',
  address: '--address',
};

export const total = (d: Day) => Object.values(d.byHarness).reduce((a, n) => a + (n ?? 0), 0);

const count = (by: Partial<Record<Harness, number | null>>) =>
  Object.values(by).reduce<number>((a, n) => a + (n ?? 0), 0);

/** A day's cost, of one AI or of all: never nothing spent where a cost was not given. */
export function spent(d: Day, harness?: Harness): string {
  const runs = harness ? (d.runsBy[harness] ?? 0) : d.runs;
  const unpriced = harness ? (d.unpricedBy[harness] ?? 0) : count(d.unpricedBy);
  if (!runs) return '–';
  if (unpriced >= runs) return 'not given';
  const sum = usd(harness ? (d.byHarness[harness] ?? 0) : total(d));
  return unpriced ? `${sum} and ${unpriced} without a cost` : sum;
}

/** Of the days that have a cost. */
export function average(days: Day[]): number | undefined {
  const priced = days.filter((d) => d.runs > count(d.unpricedBy));
  return priced.length ? priced.reduce((a, d) => a + total(d), 0) / priced.length : undefined;
}

const iso = (ts: number) => {
  const d = new Date(ts);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
};
export const dayTime = (day: string) => new Date(`${day}T12:00:00`).getTime();

/** Every day of the period, oldest first, whether or not the engine listed it. */
export function byDays(days: Day[], count: number, now = Date.now()): Day[] {
  const held = new Map(days.map((d) => [d.day, d]));
  return Array.from({ length: count }, (_, i) => {
    const d = new Date(now);
    d.setDate(d.getDate() - (count - 1 - i));
    const day = iso(d.getTime());
    return held.get(day) ?? { day, runs: 0, byHarness: {}, runsBy: {}, unpricedBy: {} };
  });
}

const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const about = (n: number, estimated: boolean) => `${estimated ? 'about ' : ''}${usd(n)}`;

export function costHead(
  r: Analysis,
  days: 7 | 30,
  harness?: Harness,
  day?: Day,
  now = Date.now(),
): string {
  const who = harness ? ` with ${HARNESS_NAMES[harness]}` : '';
  if (day) {
    const n = dayName(dayTime(day.day), now);
    const when = n === 'Today' || n === 'Yesterday' ? n.toLowerCase() : `on ${n}`;
    const unpriced = count(day.unpricedBy);
    const none = day.runs > 0 && unpriced >= day.runs;
    const cost = none ? 'cost not given' : about(total(day), r.estimated);
    const rest = !none && unpriced ? `, ${unpriced} without a cost` : '';
    return sentence(`${cost}${who} ${when}, for ${plural(day.runs, 'task')}${rest}.`);
  }
  const per =
    days === 7 ? ['this week', 'last week'] : ['in the last 30 days', 'in the 30 days before'];
  if (r.usd === undefined) return sentence(`cost not given${who} ${per[0]}.`);
  const d = r.usd - (r.previousUsd ?? 0);
  const than = days === 7 ? per[1] : 'in the 30 days before';
  const compared = !r.previousUsd
    ? 'nothing to compare with yet'
    : Math.abs(d) < 0.005
      ? `the same as ${days === 7 ? 'last week' : 'the 30 days before'}`
      : `${usd(Math.abs(d))} ${d < 0 ? 'less' : 'more'} than ${than}`;
  return sentence(`${about(r.usd, r.estimated)}${who} ${per[0]}, ${compared}.`);
}

export function dayLabel(d: Day, estimated: boolean, now = Date.now()): string {
  const name = dayName(dayTime(d.day), now);
  if (!d.runs) return `${name}: no tasks`;
  const tasks = plural(d.runs, 'task');
  const unpriced = count(d.unpricedBy);
  if (unpriced >= d.runs) return `${name}: ${tasks}, no cost given`;
  const rest = unpriced ? ` and ${unpriced} without a cost` : '';
  return `${name}: ${about(total(d), estimated)}${rest}, ${tasks}. ${ORDER.filter(
    (h) => d.runsBy[h],
  )
    .map((h) => `${HARNESS_NAMES[h]} ${spent(d, h)}`)
    .join(', ')}`;
}

const join = (a: string[]) =>
  a.length < 2 ? a.join('') : `${a.slice(0, -1).join(', ')} and ${a.at(-1)}`;
const rate = (r: Row) => Math.round((r.finished / r.runs) * 100);
const name = (r: Row) => r.name;
const ENOUGH = 5;

export function adviceHead(rows: Row[]): string {
  const used = rows.filter((r) => r.runs);
  const fair = used.filter((r) => r.runs >= ENOUGH);
  if (!used.length) return 'No tasks here to compare.';
  if (fair.length < 2) {
    const one = used.length === 1 ? used[0] : undefined;
    if (!one) return 'Too few tasks to say which AI is better.';
    return one.runs < ENOUGH
      ? `Too few ${name(one)} tasks to judge, only ${one.runs}.`
      : `${name(one)} finished ${rate(one)}% of ${one.runs} tasks. Choose All to compare.`;
  }
  const top = Math.max(...fair.map(rate));
  const best = fair.filter((r) => rate(r) === top);
  const priced = fair.filter((r) => r.usdPerRun !== undefined);
  const low = Math.min(...priced.map((r) => r.usdPerRun as number));
  // Cheapest is said only when every one compared has a price.
  const cheap = priced.length === fair.length ? priced.find((r) => r.usdPerRun === low) : undefined;
  let s =
    best.length > 1
      ? `${join(best.map(name))} finish equally often.${cheap ? ` ${name(cheap)} is cheapest.` : ''}`
      : !cheap
        ? `${name(best[0] as Row)} finishes most.`
        : best[0] === cheap
          ? `${name(cheap)} finishes most and is cheapest.`
          : `${name(best[0] as Row)} finishes most. ${name(cheap)} is cheapest.`;
  const few = used.filter((r) => r.runs < ENOUGH);
  if (few.length) s += ` Too few ${join(few.map(name))} tasks to judge.`;
  return s;
}

export function compare(rows: Row[], estimated: boolean) {
  const fair = rows.filter((r) => r.runs >= ENOUGH);
  const metrics = [
    {
      name: 'Finished without trouble',
      v: rate,
      show: (r: Row) => `${rate(r)}%`,
      pick: Math.max,
      bar: true,
    },
    {
      name: 'Usual time',
      v: (r: Row) => r.medianMs,
      show: (r: Row) => (r.medianMs === undefined ? 'not given' : dur(r.medianMs)),
      pick: Math.min,
    },
    {
      name: 'Cost per task',
      v: (r: Row) => (r.usdPerRun === undefined ? undefined : Number(r.usdPerRun.toFixed(2))),
      show: (r: Row) => (r.usdPerRun === undefined ? 'not given' : about(r.usdPerRun, estimated)),
      pick: Math.min,
    },
    { name: 'Tasks', v: (r: Row) => r.runs, show: (r: Row) => num(r.runs) },
  ];
  const best = metrics.map((m) => {
    const values = fair.map(m.v).filter((v): v is number => v !== undefined);
    return m.pick && values.length > 1 ? m.pick(...values) : undefined;
  });
  return rows.map((r) => ({
    harness: r.harness,
    profile: r.profile,
    name: r.name,
    few: r.runs < ENOUGH,
    metrics: metrics.map((m, i) => ({
      name: m.name,
      value: m.show(r),
      best: r.runs >= ENOUGH && best[i] !== undefined && best[i] === m.v(r),
      bar: m.bar ? rate(r) : undefined,
    })),
  }));
}

export function troubleHead(r: Analysis): string {
  const runs = r.harnesses.reduce((a, h) => a + h.runs, 0);
  const failed = r.failures.reduce((a, f) => a + f.runs, 0);
  if (!runs) return 'No tasks ran, so nothing went wrong.';
  if (!failed) return `Nothing failed in ${plural(runs, 'task')}.`;
  const [top, next] = [...r.failures].sort((a, b) => b.runs - a.runs);
  if (!top) return '';
  const head = `${failed} of ${plural(runs, 'task')} failed`;
  const reason = top.reason.replace(/\.$/, '');
  const why = /^(Claude|Codex|Command Code|Lemnos)\b/.test(reason)
    ? reason
    : reason.charAt(0).toLowerCase() + reason.slice(1);
  if (next && next.runs === top.runs) return `${head}, with no single main reason.`;
  return r.failures.length === 1 ? `${head}: ${why}.` : `${head}, most often: ${why}.`;
}

export function niceScale(max: number) {
  const raw = (max || 1) / 2.5;
  const p = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((k) => k * p).find((v) => v >= raw - 1e-9) ?? p * 10;
  return { step, top: Math.max(step, Math.ceil((max || 1) / step - 1e-9) * step) };
}
