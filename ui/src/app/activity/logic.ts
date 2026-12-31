import type { ActivityFilter, RunRow, Step } from '../lib/contract';
import type { ActivityEntry } from '../settings/engine';
import { dayName, plural } from './format';

export type AppEvent = ActivityEntry & { time: number };

/** The engine's own Activity, less what only repeats a chat act: that run is listed already. */
export const eventsOf = (entries: ActivityEntry[]): AppEvent[] =>
  entries.filter((e) => e.module !== 'chat').map((e) => ({ ...e, time: new Date(e.at).getTime() }));

export type Row = { run: RunRow; event?: undefined } | { event: AppEvent; run?: undefined };

const when = (r: Row) => r.run?.began ?? r.event!.time;

/** Runs and events newest first under day names. Events below `floor` wait for older runs. */
export function interleave(runs: RunRow[], events: AppEvent[], floor: number, now = Date.now()) {
  const rows: Row[] = [
    ...runs.map((run) => ({ run })),
    ...events.filter((e) => e.time >= floor).map((event) => ({ event })),
  ].sort((a, b) => when(b) - when(a));
  const groups: { day: string; items: Row[] }[] = [];
  for (const row of rows) {
    const day = dayName(when(row), now);
    const last = groups.at(-1);
    if (last?.day === day) last.items.push(row);
    else groups.push({ day, items: [row] });
  }
  return groups;
}

export const OUTCOMES: Record<RunRow['outcome'], string> = {
  working: 'Working',
  done: 'Done',
  failed: 'Failed',
  stopped: 'Stopped',
  limited: 'Paused at a limit',
  interrupted: 'Interrupted',
};

export type Tone = '' | 'need' | 'live';

/** Only what the harness reported: it never says that nothing changed. */
export function outcomeLine(run: RunRow): { text: string; tone: Tone } {
  const parts = [OUTCOMES[run.outcome]];
  if (run.files.length) parts.push(`${plural(run.files.length, 'file')} changed`);
  if (run.blocked) parts.push(`${plural(run.blocked, 'step')} blocked`);
  const trouble = run.outcome === 'failed' || (run.blocked > 0 && !run.files.length);
  return {
    text: parts.join(', '),
    tone: trouble ? 'need' : run.outcome === 'working' ? 'live' : '',
  };
}

export type Finding = { level: 'warn' | 'bad'; word: 'Blocked' | 'Problem'; text: string };

/** Blocked and failed steps, then why the run ended badly. */
export function findings(run: RunRow, steps: Step[]): Finding[] {
  const found: Finding[] = [];
  for (const s of steps) {
    if (s.state === 'blocked')
      found.push({
        level: 'warn',
        word: 'Blocked',
        text: s.reason ? `${s.label}. ${s.reason}` : `${s.label}.`,
      });
    else if (s.state === 'failed') {
      const why = s.reason
        ? `. ${s.reason}`
        : s.exitCode === undefined
          ? ' failed.'
          : ` failed, exit code ${s.exitCode}.`;
      found.push({ level: 'bad', word: 'Problem', text: `${s.label}${why}` });
    }
  }
  if (run.reason && run.outcome !== 'done')
    found.push({ level: 'bad', word: 'Problem', text: run.reason });
  return found;
}

export type DiffLine = { kind: 'add' | 'del' | 'ctx' | 'hunk'; sign: string; text: string };

export function parseDiff(diff: string): DiffLine[] {
  const lines = diff.replace(/\n$/, '').split('\n');
  const out: DiffLine[] = [];
  let inHunk = false;
  for (const line of lines) {
    if (line.startsWith('@@')) {
      inHunk = true;
      out.push({ kind: 'hunk', sign: '', text: line });
      continue;
    }
    if (!inHunk && /^(diff |index |--- |\+\+\+ )/.test(line)) continue;
    const sign = line[0] === '+' || line[0] === '-' ? line[0] : ' ';
    const kind = sign === '+' ? 'add' : sign === '-' ? 'del' : 'ctx';
    out.push({ kind, sign, text: /^[+\- ]/.test(line) ? line.slice(1) : line });
  }
  return out;
}

export type ReportedFile = {
  path: string;
  added?: number;
  removed?: number;
  diffs: string[];
  trimmed: boolean;
};

const sum = (a: number | undefined, b: number | undefined) =>
  a === undefined ? b : b === undefined ? a : a + b;

export function filesOf(run: RunRow, steps: Step[]): ReportedFile[] {
  const files = new Map<string, ReportedFile>(
    run.files.map((path) => [path, { path, diffs: [], trimmed: false }]),
  );
  for (const s of steps) {
    for (const f of s.files ?? []) {
      const file = files.get(f.path) ?? { path: f.path, diffs: [], trimmed: false };
      files.set(f.path, file);
      file.added = sum(file.added, f.added);
      file.removed = sum(file.removed, f.removed);
      if (f.diff) file.diffs.push(f.diff);
      else if (s.trimmed) file.trimmed = true;
    }
  }
  return [...files.values()];
}

export const hay = (s: Step) =>
  [
    s.label,
    s.command,
    s.output,
    s.reason,
    s.thinking,
    ...(s.files ?? []).flatMap((f) => [f.path, f.diff]),
    ...(s.links ?? []).flatMap((l) => [l.title, l.url]),
  ].filter((x): x is string => !!x);

export const has = (values: string[], q: string) =>
  values.some((v) => v.toLowerCase().includes(q.toLowerCase()));

export function stepMatches(s: Step, filter: ActivityFilter, q: string): boolean {
  const kind =
    filter === 'all' ||
    (filter === 'files' && (s.kind === 'change' || !!s.files?.length)) ||
    (filter === 'commands' && s.kind === 'run') ||
    (filter === 'web' && s.kind === 'web') ||
    (filter === 'trouble' && (s.state === 'blocked' || s.state === 'failed'));
  return kind && (!q || has(hay(s), q));
}

/** What "Every step" says when it lists none: only what is known to be true. */
export function emptySteps(view: {
  run: RunRow;
  /** How many steps are held, shown or not. */
  steps: number;
  /** There are steps before those held. */
  older: boolean;
  filter: ActivityFilter;
  q: string;
  answer: string;
}): string {
  const { run, older, filter, q } = view;
  const why: string[] = [];
  const bad = run.outcome !== 'done' && run.outcome !== 'working';
  if (
    bad &&
    ((filter === 'trouble' && run.outcome !== 'stopped') || (q && has([run.reason ?? ''], q)))
  )
    why.push(`${OUTCOMES[run.outcome]}.`, ...(run.reason ? [run.reason.replace(/\.?$/, '.')] : []));
  if (filter === 'files' && run.files.length) why.push('It changed the files above.');
  if (q) {
    const places = [
      has([run.title], q) && 'its title',
      has([run.ask], q) && (run.why ? 'why it began' : 'what you asked'),
      has([view.answer], q) && 'what it said',
      has(run.files, q) && 'the files above',
    ].filter(Boolean);
    if (places.length) why.push(`The search matches ${places.join(' and ')}.`);
  }
  const rest = older
    ? 'No step shown matches.'
    : !view.steps
      ? run.outcome === 'working'
        ? 'No steps yet.'
        : 'It reported no steps.'
      : filter !== 'all' || q
        ? 'None of its steps match.'
        : 'No main steps. Choose Everything to see the rest.';
  return [...why, rest].join(' ');
}

export function highlight(text: string, q: string): { t: string; hit: boolean }[] {
  if (!q) return [{ t: text, hit: false }];
  const low = text.toLowerCase();
  const needle = q.toLowerCase();
  const out: { t: string; hit: boolean }[] = [];
  let at = 0;
  for (let j = low.indexOf(needle); j >= 0; j = low.indexOf(needle, at)) {
    if (j > at) out.push({ t: text.slice(at, j), hit: false });
    out.push({ t: text.slice(j, j + needle.length), hit: true });
    at = j + needle.length;
  }
  if (at < text.length) out.push({ t: text.slice(at), hit: false });
  return out;
}

export type Item =
  | { type: 'step'; key: string; step: Step; helped: boolean }
  | { type: 'fold'; key: string; ms: number; steps: Step[]; helped: boolean };

export const tookMs = (s: Step) => Math.max(0, (s.ended ?? s.began) - s.began);

/** The steps as listed: thinking folded into one quiet line, unless narrowed to what matches. */
export function timeline(
  steps: Step[],
  view: { filter: ActivityFilter; q: string; all: boolean },
): Item[] {
  const narrowed = view.filter !== 'all' || !!view.q;
  const helpers = new Set(steps.filter((s) => s.kind === 'helper').map((s) => s.key));
  const items: Item[] = [];
  for (const s of steps) {
    const helped = !!s.parent && helpers.has(s.parent);
    if (narrowed) {
      if (stepMatches(s, view.filter, view.q))
        items.push({ type: 'step', key: s.id, step: s, helped });
      continue;
    }
    if (s.kind === 'think') {
      const last = items.at(-1);
      if (last?.type === 'fold' && last.helped === helped) {
        last.steps.push(s);
        last.ms += tookMs(s);
      } else items.push({ type: 'fold', key: `${s.id}:t`, ms: tookMs(s), steps: [s], helped });
    } else if (view.all || s.kind !== 'plan')
      items.push({ type: 'step', key: s.id, step: s, helped });
  }
  return items;
}

/** A later answer holds only what changed; nothing is lost by putting it over what is held. */
export function mergeSteps(held: Step[], later: Step[]): Step[] {
  const all = new Map(held.map((s) => [s.id, s]));
  for (const s of later) all.set(s.id, s);
  return [...all.values()].sort((a, b) => a.began - b.began);
}
