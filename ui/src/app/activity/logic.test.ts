import { describe, expect, it } from 'vitest';
import type { RunRow, Step } from '../lib/contract';
import { clock, cost, dayName, dur } from './format';
import {
  emptySteps,
  eventsOf,
  filesOf,
  findings,
  highlight,
  interleave,
  mergeSteps,
  outcomeLine,
  parseDiff,
  stepMatches,
  timeline,
} from './logic';

const NOW = new Date(2026, 11, 31, 12, 0).getTime();

const run = (over: Partial<RunRow> = {}): RunRow => ({
  id: 'r1',
  chat: 'c1',
  title: 'Tidy the garden list',
  ask: 'Sort it',
  profile: 'p1',
  harness: 'claude',
  outcome: 'done',
  began: NOW - 60_000,
  ended: NOW - 30_000,
  blocked: 0,
  files: [],
  steps: 0,
  ...over,
});

let n = 0;
const step = (over: Partial<Step> = {}): Step => {
  n += 1;
  return {
    id: `s${n}`,
    key: `k${n}`,
    run: 'r1',
    rev: n,
    kind: 'run',
    label: `Step ${n}`,
    state: 'done',
    began: 1000 * n,
    ended: 1000 * n + 500,
    trimmed: false,
    cut: false,
    ...over,
  };
};

describe('format', () => {
  it('says durations as the prototype does', () => {
    expect(dur(0)).toBe('1 ms');
    expect(dur(41)).toBe('41 ms');
    expect(dur(2500)).toBe('2.5 s');
    expect(dur(41_200)).toBe('41 s');
    expect(dur(120_000)).toBe('2 min');
    expect(dur(134_000)).toBe('2 min 14 s');
    expect(dur(119_800)).toBe('2 min');
  });
  it('marks estimated and missing costs', () => {
    expect(cost(0.5, false)).toBe('$0.50');
    expect(cost(0.5, true)).toBe('about $0.50');
    expect(cost(undefined, false)).toBe('not given');
  });
  it('names days and times', () => {
    expect(dayName(NOW, NOW)).toBe('Today');
    expect(dayName(NOW - 86_400_000, NOW)).toBe('Yesterday');
    expect(dayName(new Date(2026, 11, 28, 9).getTime(), NOW)).toBe('Mon 28 Dec');
    expect(clock(new Date(2026, 11, 28, 9, 5).getTime())).toBe('09:05');
  });
});

describe('runs by day', () => {
  it('groups newest first under day names', () => {
    const groups = interleave(
      [run({ id: 'a' }), run({ id: 'b', began: NOW - 86_400_000 }), run({ id: 'c' })],
      [],
      0,
      NOW,
    );
    expect(groups.map((g) => [g.day, g.items.map((i) => i.run?.id)])).toEqual([
      ['Today', ['a', 'c']],
      ['Yesterday', ['b']],
    ]);
  });
});

describe('outcome line', () => {
  it('never says that nothing changed', () => {
    expect(outcomeLine(run())).toEqual({ text: 'Done', tone: '' });
    expect(outcomeLine(run({ files: ['a', 'b'] })).text).toBe('Done, 2 files changed');
    expect(outcomeLine(run({ files: ['a'], blocked: 1 })).text).toBe(
      'Done, 1 file changed, 1 step blocked',
    );
  });
  it('is red for trouble and amber while working', () => {
    expect(outcomeLine(run({ blocked: 2 }))).toEqual({
      text: 'Done, 2 steps blocked',
      tone: 'need',
    });
    expect(outcomeLine(run({ outcome: 'failed' })).tone).toBe('need');
    expect(outcomeLine(run({ outcome: 'working' }))).toEqual({ text: 'Working', tone: 'live' });
    expect(outcomeLine(run({ outcome: 'limited' })).text).toBe('Paused at a limit');
    expect(outcomeLine(run({ outcome: 'interrupted' })).text).toBe('Interrupted');
  });
});

describe('findings', () => {
  it('lists failed and blocked steps the harness reported, blocked and failed only', () => {
    const found = findings(run(), [
      step(),
      step({ state: 'blocked', label: 'Write outside', reason: 'Needs approval' }),
      step({ state: 'failed', label: 'Run tests', exitCode: 1 }),
    ]);
    expect(found).toEqual([
      { level: 'warn', word: 'Blocked', text: 'Write outside. Needs approval' },
      { level: 'bad', word: 'Problem', text: 'Run tests failed, exit code 1.' },
    ]);
  });
  it('gives the reason the run ended badly', () => {
    expect(findings(run({ outcome: 'failed', reason: 'Signed out' }), [])).toEqual([
      { level: 'bad', word: 'Problem', text: 'Signed out' },
    ]);
  });
  it('is empty for a clean run', () => {
    expect(findings(run(), [step()])).toEqual([]);
  });
});

describe('diffs and files', () => {
  it('reads a unified diff without its file header', () => {
    expect(parseDiff('--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new\n same\n')).toEqual([
      { kind: 'hunk', sign: '', text: '@@ -1 +1 @@' },
      { kind: 'del', sign: '-', text: 'old' },
      { kind: 'add', sign: '+', text: 'new' },
      { kind: 'ctx', sign: ' ', text: 'same' },
    ]);
  });
  it('keeps a removed line that begins with dashes inside a hunk', () => {
    expect(parseDiff('@@ @@\n--- note')[1]).toEqual({ kind: 'del', sign: '-', text: '-- note' });
  });
  it('lists only files the harness named, with what it gave', () => {
    const files = filesOf(run({ files: ['a.ts', 'b.ts'] }), [
      step({ kind: 'change', files: [{ path: 'a.ts', added: 2, removed: 1, diff: '+x' }] }),
      step({ kind: 'change', files: [{ path: 'a.ts', added: 1 }] }),
      step({ kind: 'change', trimmed: true, files: [{ path: 'b.ts' }] }),
    ]);
    expect(files).toEqual([
      { path: 'a.ts', added: 3, removed: 1, diffs: ['+x'], trimmed: false },
      { path: 'b.ts', added: undefined, removed: undefined, diffs: [], trimmed: true },
    ]);
  });
});

describe('matching', () => {
  it('filters by kind and state', () => {
    expect(stepMatches(step({ kind: 'change' }), 'files', '')).toBe(true);
    expect(stepMatches(step({ kind: 'run' }), 'commands', '')).toBe(true);
    expect(stepMatches(step({ kind: 'read' }), 'commands', '')).toBe(false);
    expect(stepMatches(step({ kind: 'web' }), 'web', '')).toBe(true);
    expect(stepMatches(step({ state: 'blocked' }), 'trouble', '')).toBe(true);
    expect(stepMatches(step(), 'trouble', '')).toBe(false);
  });
  it('searches commands, output, files and links', () => {
    expect(stepMatches(step({ command: 'make seeds' }), 'all', 'SEEDS')).toBe(true);
    expect(stepMatches(step({ files: [{ path: 'seeds.md' }] }), 'all', 'seeds')).toBe(true);
    expect(stepMatches(step({ links: [{ title: 'Seeds', url: 'u' }] }), 'all', 'seed')).toBe(true);
    expect(stepMatches(step(), 'all', 'seeds')).toBe(false);
  });
  it('splits text around matches', () => {
    expect(highlight('aXbx', 'x')).toEqual([
      { t: 'a', hit: false },
      { t: 'X', hit: true },
      { t: 'b', hit: false },
      { t: 'x', hit: true },
    ]);
    expect(highlight('abc', '')).toEqual([{ t: 'abc', hit: false }]);
  });
});

describe('timeline', () => {
  const think = (began: number, ended: number) =>
    step({ kind: 'think', label: 'Thinking', began, ended, thinking: 'hm' });
  it('folds thinking that follows thinking into one line', () => {
    const items = timeline([think(0, 2000), think(2000, 3000), step({ began: 3000 })], {
      filter: 'all',
      q: '',
      all: false,
    });
    expect(items.map((i) => i.type)).toEqual(['fold', 'step']);
    expect(items[0]).toMatchObject({ ms: 3000 });
  });
  it('hides plans until everything is asked for', () => {
    const steps = [step({ kind: 'plan' }), step()];
    expect(timeline(steps, { filter: 'all', q: '', all: false })).toHaveLength(1);
    expect(timeline(steps, { filter: 'all', q: '', all: true })).toHaveLength(2);
  });
  it('shows only matching steps when narrowed, thinking unfolded', () => {
    const items = timeline([think(0, 1), step({ kind: 'web' })], {
      filter: 'web',
      q: '',
      all: false,
    });
    expect(items.map((i) => i.type)).toEqual(['step']);
  });
  it('marks a helper’s steps', () => {
    const helper = step({ kind: 'helper', key: 'h' });
    const items = timeline([helper, step({ parent: 'h' })], { filter: 'all', q: '', all: false });
    expect(items.map((i) => i.helped)).toEqual([false, true]);
  });
});

describe('merging later answers', () => {
  it('replaces by id and keeps the order by when steps began', () => {
    const a = step({ id: 'a', began: 1 });
    const b = step({ id: 'b', began: 2 });
    expect(
      mergeSteps([b], [{ ...a }, { ...b, state: 'failed' }]).map((s) => [s.id, s.state]),
    ).toEqual([
      ['a', 'done'],
      ['b', 'failed'],
    ]);
  });
});

describe('app and device events', () => {
  const entry = (id: number, module: string | null, at: string) => ({
    id,
    module,
    title: `Entry ${id}`,
    detail: 'more',
    at,
    state: 'done' as const,
    count: 1,
    device: 'MacBook',
    kind: 'engine',
    item: null,
    here: true,
    undo: null,
    undoneAt: null,
  });
  it('leaves out what only repeats a chat act', () => {
    const events = eventsOf([
      entry(1, 'chat', '2026-12-31T09:00'),
      entry(2, null, '2026-12-31T08:00'),
    ]);
    expect(events.map((e) => e.id)).toEqual([2]);
    expect(events[0]?.time).toBe(new Date(2026, 11, 31, 8).getTime());
  });
  it('sits between runs by day, never older than the runs not yet read', () => {
    const events = eventsOf([
      entry(1, null, '2026-12-31T12:30'),
      entry(2, null, '2026-12-30T08:00'),
      entry(3, null, '2026-12-20T08:00'),
    ]);
    const list = (floor: number) =>
      interleave([run({ id: 'a' })], events, floor, NOW).map((g) => [
        g.day,
        g.items.map((i) => (i.run ? i.run.id : i.event.id)),
      ]);
    expect(list(run().began)).toEqual([['Today', [1, 'a']]]);
    expect(list(0)).toEqual([
      ['Today', [1, 'a']],
      ['Yesterday', [2]],
      ['Sun 20 Dec', [3]],
    ]);
  });
});

describe('a run with no step to show', () => {
  const view = (over: Partial<Parameters<typeof emptySteps>[0]> = {}) =>
    emptySteps({ run: run(), steps: 0, older: false, filter: 'all', q: '', answer: '', ...over });
  const limited = run({ outcome: 'limited', reason: 'Claude reached its limit.' });

  it('says it reported none', () => {
    expect(view()).toBe('It reported no steps.');
    expect(view({ run: run({ outcome: 'working' }) })).toBe('No steps yet.');
  });
  it('says why the Trouble filter holds it', () => {
    expect(view({ run: limited, filter: 'trouble' })).toBe(
      'Paused at a limit. Claude reached its limit. It reported no steps.',
    );
    expect(view({ run: run({ outcome: 'failed' }), filter: 'trouble' })).toBe(
      'Failed. It reported no steps.',
    );
    expect(
      view({
        run: run({ outcome: 'interrupted', reason: 'Lemnos was closed' }),
        filter: 'trouble',
      }),
    ).toBe('Interrupted. Lemnos was closed. It reported no steps.');
  });
  it('says where the search found it, and nothing it did not', () => {
    const held = run({ title: 'Leeks', ask: 'Sow the beans', files: ['garden/beds.md'] });
    const at = (q: string, more = {}) => view({ run: held, q, ...more });
    expect(at('leek')).toBe('The search matches its title. It reported no steps.');
    expect(at('beans')).toBe('The search matches what you asked. It reported no steps.');
    expect(at('beds')).toBe('The search matches the files above. It reported no steps.');
    expect(at('peas', { answer: 'Peas too', filter: 'commands' })).toBe(
      'The search matches what it said. It reported no steps.',
    );
    expect(view({ run: limited, q: 'reached' })).toBe(
      'Paused at a limit. Claude reached its limit. It reported no steps.',
    );
    expect(at('nowhere', { steps: 2 })).toBe('None of its steps match.');
  });
  it('does not deny steps that are there', () => {
    expect(view({ steps: 2 })).toBe('No main steps. Choose Everything to see the rest.');
    expect(view({ steps: 2, filter: 'commands' })).toBe('None of its steps match.');
    expect(view({ steps: 2, filter: 'web', older: true })).toBe('No step shown matches.');
    expect(view({ older: true, filter: 'web' })).toBe('No step shown matches.');
    expect(view({ run: run({ files: ['a.md'] }), filter: 'files' })).toBe(
      'It changed the files above. It reported no steps.',
    );
  });
});
