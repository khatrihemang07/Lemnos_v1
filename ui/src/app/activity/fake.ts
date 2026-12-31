// An engine with invented data, for tests and the dev page.

import type { Analysis } from '../analysis/types';
import type { ActivityFilter, Client, Harness, Profile, RunRow, Step } from '../lib/contract';
import { stepMatches } from './logic';

export const NOW = new Date(2026, 11, 31, 12, 0).getTime();

export const PROFILES: Profile[] = [
  {
    id: 'work',
    name: 'Claude work',
    harness: 'claude',
    models: ['Opus 5.6', 'Sonnet 5.6', 'Haiku 5.5'],
    isDefault: true,
  },
  {
    id: 'home',
    name: 'Claude personal',
    harness: 'claude',
    models: ['Sonnet 5.6', 'Opus 5.6'],
    isDefault: false,
  },
  {
    id: 'codex',
    name: 'Codex',
    harness: 'codex',
    models: ['GPT 6 Luna', 'GPT 5.6 Luna'],
    isDefault: false,
  },
  {
    id: 'cmd',
    name: 'Command Code',
    harness: 'commandCode',
    models: ['DeepSeek V4.1 Flash', 'DeepSeek V4'],
    isDefault: false,
  },
];

type Fake = { run: RunRow; answer: string; steps: Step[] };

function make(id: string, run: Partial<RunRow>, steps: Partial<Step>[], answer = ''): Fake {
  const began = run.began ?? NOW - 3_600_000;
  const list: Step[] = steps.map((s, i) => ({
    id: `${id}-${i}`,
    key: `${id}-k${i}`,
    run: id,
    rev: i + 1,
    kind: 'run',
    label: 'Step',
    state: 'done',
    began: began + 1000 + i * 2500,
    ended: began + 1400 + i * 2500,
    trimmed: false,
    cut: false,
    ...s,
  }));
  const files = [
    ...new Set(list.flatMap((s) => (s.state === 'done' ? (s.files ?? []).map((f) => f.path) : []))),
  ];
  return {
    answer,
    steps: list,
    run: {
      id,
      chat: `chat-${id}`,
      title: 'Run',
      ask: 'Do it.',
      profile: 'work',
      harness: 'claude',
      model: 'Opus 5.6',
      outcome: 'done',
      began,
      ended: began + 41_000,
      usage: {
        input: 1200,
        cacheRead: 61_000,
        cacheWrite: 800,
        output: 940,
        usd: 0.21,
        estimated: false,
      },
      blocked: list.filter((s) => s.state === 'blocked').length,
      files,
      steps: list.length,
      ...run,
    },
  };
}

export const RUNS: Fake[] = [
  make(
    'seeds',
    {
      title: 'Sort the seed list',
      ask: 'Read NOTES.md, run the check and see it fail, fix sort.py, run it again and write CHANGES.md. Then find when to sow leeks.',
      began: new Date(2026, 11, 31, 0, 14).getTime(),
    },
    [
      { kind: 'plan', label: 'Planned: read NOTES.md' },
      { kind: 'read', label: 'Read NOTES.md', output: 'Sort by sowing month, then by name.\n' },
      {
        kind: 'run',
        label: 'Run the check and show sources',
        state: 'blocked',
        command: 'python3 check_sort.py; echo "exit=$?"; cat sort.py',
        reason: 'This command has several parts. One of them needs approval.',
      },
      {
        kind: 'run',
        label: 'Run the check',
        command: 'python3 check_sort.py',
        output: '1 check passed',
        exitCode: 0,
      },
      {
        kind: 'think',
        label: 'Thought about it',
        thinking:
          'The check passed although the notes say it should fail. sort.py sorts by name only.',
        began: new Date(2026, 11, 31, 0, 14).getTime() + 10_000,
        ended: new Date(2026, 11, 31, 0, 14).getTime() + 13_200,
      },
      {
        kind: 'change',
        label: 'Changed sort.py',
        began: new Date(2026, 11, 31, 0, 14).getTime() + 14_000,
        ended: new Date(2026, 11, 31, 0, 14).getTime() + 14_100,
        files: [
          {
            path: 'sort.py',
            added: 1,
            removed: 1,
            diff: '@@ -1,2 +1,2 @@\n def order(seeds):\n-    return sorted(seeds, key=name)\n+    return sorted(seeds, key=lambda s: (s.month, s.name))\n',
          },
        ],
      },
      {
        kind: 'change',
        label: 'Wrote CHANGES.md',
        began: new Date(2026, 11, 31, 0, 14).getTime() + 16_000,
        ended: new Date(2026, 11, 31, 0, 14).getTime() + 16_100,
        files: [
          {
            path: 'CHANGES.md',
            added: 3,
            removed: 0,
            diff: '+# Changes\n+\n+Seeds are sorted by sowing month.\n',
          },
        ],
      },
      {
        kind: 'web',
        label: 'Searched the web',
        command: 'when to sow leeks',
        links: [{ title: 'Sowing leeks', url: 'https://example.com/leeks' }],
        began: new Date(2026, 11, 31, 0, 14).getTime() + 18_000,
        ended: new Date(2026, 11, 31, 0, 14).getTime() + 22_000,
      },
    ],
    'The list now sorts by **sowing month**, and `CHANGES.md` says so. Leeks are sown from March.',
  ),
  make(
    'helper',
    {
      title: 'Fix it with a helper',
      ask: 'Start one helper to read the files, then fix sort.py.',
      began: new Date(2026, 11, 31, 0, 17).getTime(),
      blocked: 1,
    },
    [
      {
        kind: 'helper',
        key: 'h',
        label: 'Started a helper to read the files',
        output: 'Say what sort.py should do.',
        ended: new Date(2026, 11, 31, 0, 17).getTime() + 9000,
      },
      { kind: 'read', parent: 'h', label: 'Read sort.py' },
      {
        kind: 'run',
        label: 'Delete the old list',
        state: 'blocked',
        command: 'rm old.txt',
        reason: 'Removing files needs approval.',
      },
    ],
  ),
  make(
    'explain',
    {
      title: 'Fix it and explain each step',
      profile: 'codex',
      harness: 'codex',
      model: 'GPT 6 Luna',
      began: new Date(2026, 11, 31, 0, 17).getTime() - 1000,
      usage: { input: 9000, cacheRead: 0, cacheWrite: 0, output: 500, estimated: false },
    },
    [
      {
        kind: 'run',
        label: 'Ran the check',
        command: 'python3 check_sort.py',
        output: 'AssertionError',
        exitCode: 1,
        state: 'failed',
      },
      { kind: 'change', label: 'Changed sort.py', files: [{ path: 'sort.py' }], trimmed: true },
    ],
  ),
  make(
    'locked',
    {
      title: 'The same, without full access',
      profile: 'cmd',
      harness: 'commandCode',
      model: 'DeepSeek V4',
      began: new Date(2026, 11, 30, 22, 5).getTime(),
      outcome: 'failed',
      reason: 'Reached its usage limit',
      usage: { input: 4000, cacheRead: 100, cacheWrite: 0, output: 90, usd: 0.02, estimated: true },
    },
    [
      {
        kind: 'change',
        label: 'Change sort.py',
        state: 'blocked',
        reason: 'It may not change files.',
      },
      { kind: 'run', label: 'Run the check', state: 'blocked', reason: 'It may not run commands.' },
    ],
  ),
];

export function analysisOf(days: 7 | 30, harness?: Harness, day?: string): Analysis {
  let seed = 11;
  const rnd = () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  const AIS = ['claude', 'codex', 'commandCode'] as const;
  const TITLES = [
    'Fix the failing sort check',
    'Rename the garden photos',
    'Update the reading page',
    'Find what fills the disk',
    'Notes from the talk',
    'Clean up old branches',
    'Write the release notes',
    'Sort the recipe folder',
  ];
  const WHY = [
    'Reached its usage limit',
    'The tests still failed',
    'Was signed out',
    'Could not reach the web',
  ];
  type T = {
    b: number;
    ai: (typeof AIS)[number];
    secs: number;
    usd: number;
    end: 'done' | 'failed' | 'stopped';
    title: string;
    why: string;
  };
  const all: T[] = [];
  for (let b = 0; b < 60; b++) {
    const at = new Date(Date.UTC(2026, 11, 30 - b)).getUTCDay();
    const n = Math.floor(rnd() * (at % 6 ? 6 : 3)) + (b === 0 ? 3 : 0);
    for (let i = 0; i < n; i++) {
      const r = rnd();
      const ai = r < 0.55 ? 'claude' : r < 0.83 ? 'codex' : 'commandCode';
      const secs = Math.round(30 + rnd() * rnd() * 560);
      const x = rnd();
      const bad = { claude: 0.05, codex: 0.12, commandCode: 0.22 }[ai];
      const title = TITLES[Math.floor(rnd() * TITLES.length)]!;
      const end = x < bad ? 'failed' : x < bad + 0.04 ? 'stopped' : 'done';
      rnd();
      if (rnd() < 0.1) rnd();
      const why = x < bad ? WHY[Math.floor(rnd() * 4)]! : '';
      all.push({
        b,
        ai,
        secs,
        usd: +(secs * { claude: 0.0036, codex: 0.0017, commandCode: 0.0004 }[ai]).toFixed(2),
        end,
        title,
        why,
      });
    }
  }
  const iso = (b: number) => {
    const d = new Date(2026, 11, 31 - b);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  };
  const span = all.filter((t) => t.b < days && (!harness || t.ai === harness));
  const before = all.filter((t) => t.b >= days && t.b < days * 2 && (!harness || t.ai === harness));
  const sum = (l: T[]) => l.reduce((a, t) => a + t.usd, 0);
  const alone = day ? span.filter((t) => iso(t.b) === day) : span;
  const failed = alone.filter((t) => t.end === 'failed');
  return {
    usd: sum(span),
    previousUsd: sum(before),
    estimated: true,
    unpriced: 0,
    days: Array.from({ length: days }, (_, i) => {
      const b = days - 1 - i;
      const byHarness: Partial<Record<Harness, number>> = {};
      const runsBy: Partial<Record<Harness, number>> = {};
      for (const t of span.filter((x) => x.b === b)) {
        byHarness[t.ai] = (byHarness[t.ai] ?? 0) + t.usd;
        runsBy[t.ai] = (runsBy[t.ai] ?? 0) + 1;
      }
      const runs = span.filter((x) => x.b === b).length;
      return { day: iso(b), runs, byHarness, runsBy, unpricedBy: {} };
    }),
    harnesses: AIS.map((ai) => {
      const l = alone.filter((t) => t.ai === ai);
      const times = l.map((t) => t.secs).sort((a, b) => a - b);
      return {
        harness: ai,
        profile: ai,
        runs: l.length,
        finished: l.filter((t) => t.end === 'done').length,
        medianMs: l.length ? times[times.length >> 1]! * 1000 : undefined,
        usdPerRun: l.length ? sum(l) / l.length : undefined,
      };
    }).filter((h) => h.runs),
    failures: WHY.map((reason) => {
      const these = failed.filter((t) => t.why === reason);
      const byHarness: Partial<Record<Harness, number>> = {};
      for (const t of these) byHarness[t.ai] = (byHarness[t.ai] ?? 0) + 1;
      return { reason, runs: these.length, last: 'locked', byHarness };
    })
      .filter((f) => f.runs)
      .sort((a, b) => b.runs - a.runs),
    longest: [...alone]
      .sort((a, b) => b.secs - a.secs)
      .slice(0, 5)
      .map((t, i) => ({
        ...RUNS[0]!.run,
        id: `long${i}`,
        title: t.title,
        harness: t.ai,
        profile: t.ai === 'claude' ? 'work' : t.ai === 'codex' ? 'codex' : 'cmd',
        began: new Date(2026, 11, 31 - t.b, 9).getTime(),
        ended: new Date(2026, 11, 31 - t.b, 9).getTime() + t.secs * 1000,
        outcome: t.end,
        reason: t.why || undefined,
        blocked: 0,
        files: [],
        usage: { input: 0, cacheRead: 0, cacheWrite: 0, output: 0, usd: t.usd, estimated: true },
      })),
  };
}

export type FakeState = { empty?: boolean; fail?: boolean; long?: boolean };

export function fakeClient(state: FakeState = {}) {
  const listeners = new Set<() => void>();
  const acts: [string, unknown][] = [];
  const data: Fake[] = state.empty ? [] : structuredClone(RUNS);
  if (state.long && data[0]) {
    data[0].run.title = `${'A very long title that goes on and on '.repeat(5)}end`;
    data[0].run.ask = `${data[0].run.ask} ${'unbroken'.repeat(30)}`;
    data[0].steps[3]!.command = `python3 ${'very_long_name_'.repeat(20)}.py`;
  }
  const client = {
    async query(name: string, input: never): Promise<unknown> {
      if (state.fail) throw new Error('Could not reach the engine.');
      const q = input as {
        filter?: ActivityFilter;
        search?: string;
        id?: string;
        after?: number;
        days?: 7 | 30;
        day?: string;
        harness?: Harness;
      };
      if (name === 'activity') {
        const filter = q.filter ?? 'all';
        const search = (q.search ?? '').toLowerCase();
        const fits = (f: Fake, k: ActivityFilter) =>
          k === 'all' || f.steps.some((s) => stepMatches(s, k, ''));
        const runs = data
          .filter((f) => fits(f, filter))
          .filter(
            (f) =>
              !search ||
              [f.run.title, f.run.ask].some((t) => t.toLowerCase().includes(search)) ||
              f.steps.some((s) => stepMatches(s, 'all', search)),
          )
          .map((f) => f.run)
          .sort((a, b) => b.began - a.began);
        const counts = Object.fromEntries(
          (['all', 'files', 'commands', 'web', 'trouble'] as const).map((k) => [
            k,
            data.filter((f) => fits(f, k)).length,
          ]),
        );
        return { runs, counts, more: false };
      }
      if (name === 'run') {
        const f = data.find((x) => x.run.id === q.id) ?? data[0];
        if (!f) throw new Error('No such run');
        return {
          run: f.run,
          answer: f.answer,
          rev: Math.max(0, ...f.steps.map((s) => s.rev)),
          steps: f.steps.filter((s) => s.rev > (q.after ?? 0)),
          older: false,
          more: false,
        };
      }
      if (name === 'analysis') {
        if (state.empty)
          return {
            estimated: false,
            unpriced: 0,
            days: [],
            harnesses: [],
            failures: [],
            longest: [],
          };
        return analysisOf(q.days!, q.harness, q.day);
      }
      return [];
    },
    async act(name: string, input: unknown): Promise<unknown> {
      acts.push([name, input]);
      return undefined;
    },
    onChange(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    device: () => ({ kind: 'mac' as const, away: false }),
    async profiles() {
      return PROFILES;
    },
  };
  return {
    client: client as unknown as Client,
    acts,
    data,
    changed: () => {
      for (const l of listeners) l();
    },
  };
}
