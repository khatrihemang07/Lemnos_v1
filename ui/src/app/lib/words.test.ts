import { describe, expect, it } from 'vitest';
import { row } from './testing';
import { counting, duration, firstSentence, groups, headline, plain, status, when } from './words';

const at = (h: number, m: number, day = 31) => new Date(2026, 11, day, h, m).getTime();

describe('words', () => {
  it('gives Activity the exact time, and a step still working at least a second', () => {
    expect([duration(702, true), duration(2500, true), duration(134_000, true)]).toEqual([
      '702 ms',
      '2.5 s',
      '2 min 14 s',
    ]);
    expect([counting(0), counting(700), counting(4200)]).toEqual(['1 s', '1 s', '4 s']);
  });
  it('says how long', () => {
    expect([duration(702), duration(59_900), duration(60_000), duration(134_000)]).toEqual([
      'Under 1 s',
      '59 s',
      '1 min',
      '2 min 14 s',
    ]);
  });
  it('says when', () => {
    const now = at(22, 0);
    expect(when(now - 20_000, now)).toBe('Now');
    expect(when(at(21, 42), now)).toBe('21:42');
    expect(when(at(9, 0, 30), now)).toBe('Yesterday');
    expect(when(at(9, 0, 28), now)).toBe('Monday');
    expect(when(at(9, 0, 1), now)).toBe('1 Dec');
  });
  it('says each state in words', () => {
    expect(status(row({ state: 'working', step: 'Reading a file' }))).toEqual({
      text: 'Reading a file',
      tone: 'work',
    });
    expect(status(row({ state: 'queued' })).text).toBe('Waiting for a free place');
    expect(status(row({ state: 'limited' }))).toEqual({
      text: 'Paused, needs another AI',
      tone: 'need',
    });
    expect(status(row({ state: 'waiting', resetsAt: at(23, 0) })).text).toBe('Waiting until 23:00');
    expect(status(row({ state: 'failed' })).text).toBe('Did not finish');
    expect(status(row({ state: 'interrupted' })).text).toBe('Interrupted');
    expect(status(row({ state: 'stopped' })).text).toBe('Stopped');
    expect(status(row({ unread: true }))).toEqual({ text: 'Ready to read', tone: 'good' });
    expect(status(row()).text).toBe('Done');
  });
  it('groups into needs you, working, done, pinned first', () => {
    const g = groups([
      row({ id: 'done', at: 5 }),
      row({ id: 'pinned', pinned: true, at: 1 }),
      row({ id: 'queued', state: 'queued' }),
      row({ id: 'limited', state: 'limited' }),
      row({ id: 'new', unread: true }),
      row({ id: 'gone', archived: true }),
    ]);
    expect(g.needs.map((r) => r.id)).toEqual(['limited', 'new']);
    expect(g.working.map((r) => r.id)).toEqual(['queued']);
    expect(g.rest.map((r) => r.id)).toEqual(['pinned', 'done']);
  });
  it('sums up Home in one sentence', () => {
    expect(headline([row()], false)).toEqual({
      lead: 'Nothing is running.',
      need: '',
      calm: 'Nothing needs you.',
    });
    expect(
      headline(
        [row({ state: 'working' }), row({ id: 'b', state: 'working' }), row({ unread: true })],
        false,
      ),
    ).toEqual({ lead: 'Two working.', need: 'One needs you.', calm: '' });
    expect(headline([], true)).toEqual({ lead: 'Your Mac is away.', need: '', calm: '' });
  });
  it('sums up shorter on a phone', () => {
    expect(headline([row({ unread: true }), row({ id: 'b', unread: true })], false, true)).toEqual({
      lead: 'All quiet.',
      need: '2 need you.',
      calm: '',
    });
    expect(headline([row({ state: 'working' })], false, true).lead).toBe('1 working.');
  });
  it('strips markdown for one-line places', () => {
    expect(plain('**Big** `x`\n\n```\ncode\n```\n- one')).toBe('Big x one');
    expect(plain('| App | Size |\n|---|--:|\n| Editor | 12 MB |\n\nThat is all.')).toBe(
      'App, Size. Editor, 12 MB. That is all.',
    );
    expect(plain('a | b')).toBe('a | b');
    expect(firstSentence('All done. Nothing else.')).toBe('All done.');
  });
});
