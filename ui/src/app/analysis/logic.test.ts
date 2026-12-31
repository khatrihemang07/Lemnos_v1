import { describe, expect, it } from 'vitest';
import {
  adviceHead,
  average,
  byDays,
  compare,
  costHead,
  dayLabel,
  niceScale,
  spent,
  troubleHead,
} from './logic';
import type { Analysis } from './types';

const a = (over: Partial<Analysis> = {}): Analysis => ({
  usd: 5,
  previousUsd: 6,
  estimated: false,
  unpriced: 0,
  days: [],
  harnesses: [],
  failures: [],
  longest: [],
  ...over,
});
const h = (
  harness: 'claude' | 'codex' | 'commandCode',
  runs: number,
  finished: number,
  usd?: number,
) => ({
  harness,
  profile: harness,
  name: { claude: 'Claude', codex: 'Codex', commandCode: 'Command Code' }[harness],
  runs,
  finished,
  medianMs: 60_000,
  usdPerRun: usd,
});

describe('cost heading', () => {
  it('compares with the period before', () => {
    expect(costHead(a(), 7)).toBe('$5.00 this week, $1.00 less than last week.');
    expect(costHead(a({ previousUsd: 4 }), 30)).toBe(
      '$5.00 in the last 30 days, $1.00 more than in the 30 days before.',
    );
    expect(costHead(a({ previousUsd: 5 }), 7)).toBe('$5.00 this week, the same as last week.');
  });
  it('marks estimates and says when not given', () => {
    expect(costHead(a({ estimated: true }), 7, 'codex')).toBe(
      'About $5.00 with Codex this week, $1.00 less than last week.',
    );
    expect(costHead(a({ usd: undefined }), 7)).toBe('Cost not given this week.');
    expect(costHead(a({ previousUsd: undefined }), 7)).toBe(
      '$5.00 this week, nothing to compare with yet.',
    );
  });
  it('speaks of one day', () => {
    const now = new Date(2026, 11, 31, 12).getTime();
    const day = {
      day: '2026-12-30',
      runs: 3,
      byHarness: { claude: 1, codex: 0.5 },
      runsBy: { claude: 2, codex: 1 },
      unpricedBy: {},
    };
    expect(costHead(a(), 7, undefined, day, now)).toBe('$1.50 yesterday, for 3 tasks.');
    expect(dayLabel(day, false, now)).toBe('Yesterday: $1.50, 3 tasks. Claude $1.00, Codex $0.50');
    const none = { byHarness: {}, runsBy: {}, unpricedBy: {} };
    expect(dayLabel({ day: '2026-12-31', runs: 0, ...none }, false, now)).toBe('Today: no tasks');
    const unpriced = { day: '2026-12-31', runs: 1, ...none };
    unpriced.runsBy = { codex: 1 };
    unpriced.unpricedBy = { codex: 1 };
    expect(dayLabel(unpriced, false, now)).toBe('Today: 1 task, no cost given');
  });
});

describe('a cost that was not given', () => {
  const now = new Date(2026, 11, 31, 12).getTime();
  const mixed = {
    day: '2026-12-31',
    runs: 4,
    byHarness: { claude: 1 },
    runsBy: { claude: 2, codex: 2 },
    unpricedBy: { claude: 1, codex: 2 },
  };
  const bare = {
    day: '2026-12-30',
    runs: 2,
    byHarness: {},
    runsBy: { codex: 2 },
    unpricedBy: { codex: 2 },
  };
  const idle = { day: '2026-12-29', runs: 0, byHarness: {}, runsBy: {}, unpricedBy: {} };

  it('is never shown as nothing spent', () => {
    expect(spent(mixed, 'claude')).toBe('$1.00 and 1 without a cost');
    expect(spent(mixed, 'codex')).toBe('not given');
    expect(spent(mixed, 'commandCode')).toBe('–');
    expect(spent(mixed)).toBe('$1.00 and 3 without a cost');
    expect(spent(idle)).toBe('–');
  });
  it('is said in the day detail, which is also what is read aloud', () => {
    expect(dayLabel(mixed, false, now)).toBe(
      'Today: $1.00 and 3 without a cost, 4 tasks. Claude $1.00 and 1 without a cost, Codex not given',
    );
    expect(costHead(a(), 7, undefined, mixed, now)).toBe(
      '$1.00 today, for 4 tasks, 3 without a cost.',
    );
    expect(costHead(a(), 7, 'codex', bare, now)).toBe(
      'Cost not given with Codex yesterday, for 2 tasks.',
    );
  });
  it('is left out of the average', () => {
    expect(average([mixed, bare, idle])).toBe(1);
    expect(average([bare, idle])).toBeUndefined();
  });
});

describe('advice heading', () => {
  it('names who finishes most and who is cheapest', () => {
    expect(adviceHead([h('claude', 10, 10, 0.5), h('codex', 10, 8, 0.1)])).toBe(
      'Claude finishes most. Codex is cheapest.',
    );
    expect(adviceHead([h('claude', 10, 10, 0.1), h('codex', 10, 8, 0.5)])).toBe(
      'Claude finishes most and is cheapest.',
    );
  });
  it('refuses to judge a few runs', () => {
    expect(adviceHead([])).toBe('No tasks here to compare.');
    expect(adviceHead([h('claude', 2, 2)])).toBe('Too few Claude tasks to judge, only 2.');
    expect(adviceHead([h('claude', 8, 4)])).toBe(
      'Claude finished 50% of 8 tasks. Choose All to compare.',
    );
    expect(adviceHead([h('claude', 8, 4), h('codex', 1, 1)])).toBe(
      'Too few tasks to say which AI is better.',
    );
  });
  it('says nothing of price when none was given', () => {
    expect(adviceHead([h('claude', 10, 10), h('codex', 10, 8)])).toBe('Claude finishes most.');
  });
});

describe('comparison', () => {
  it('marks the best of those with enough runs', () => {
    const rows = compare([h('claude', 10, 10, 0.5), h('codex', 10, 8)], false);
    expect(rows[0]?.metrics.map((m) => [m.value, m.best])).toEqual([
      ['100%', true],
      ['1 min', true],
      ['$0.50', false],
      ['10', false],
    ]);
    expect(rows[1]?.metrics[2]?.value).toBe('not given');
  });
});

describe('trouble heading', () => {
  it('counts failures and names the main reason', () => {
    expect(troubleHead(a())).toBe('No tasks ran, so nothing went wrong.');
    expect(troubleHead(a({ harnesses: [h('claude', 3, 3)] }))).toBe('Nothing failed in 3 tasks.');
    expect(
      troubleHead(
        a({
          harnesses: [h('claude', 9, 6)],
          failures: [
            { reason: 'Signed out', runs: 2, last: 'r1', byHarness: {} },
            { reason: 'Limit', runs: 1, last: 'r2', byHarness: {} },
          ],
        }),
      ),
    ).toBe('3 of 9 tasks failed, most often: signed out.');
  });
  it('keeps the capital of a name the reason begins with', () => {
    const failures = [{ reason: 'Claude reached its limit.', runs: 1, last: 'r1', byHarness: {} }];
    expect(troubleHead(a({ harnesses: [h('claude', 2, 1)], failures }))).toBe(
      '1 of 2 tasks failed: Claude reached its limit.',
    );
  });
});

describe('chart', () => {
  it('picks round steps', () => {
    expect(niceScale(0)).toEqual({ step: 0.5, top: 1 });
    expect(niceScale(2.6)).toEqual({ step: 2, top: 4 });
  });
  it('fills each day of the period, oldest first', () => {
    const now = new Date(2026, 11, 31, 12).getTime();
    const days = byDays(
      [
        {
          day: '2026-12-30',
          runs: 2,
          byHarness: { claude: 1 },
          runsBy: { claude: 2 },
          unpricedBy: {},
        },
      ],
      7,
      now,
    );
    expect(days).toHaveLength(7);
    expect(days.at(-1)).toEqual({
      day: '2026-12-31',
      runs: 0,
      byHarness: {},
      runsBy: {},
      unpricedBy: {},
    });
    expect(days.at(-2)?.byHarness.claude).toBe(1);
  });
});
