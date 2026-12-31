import { describe, expect, it, vi } from 'vitest';
import { chatItems, taker } from './actions';
import type { ChatRow, MenuItem, Profile } from './contract';
import { row } from './testing';

const profiles: Profile[] = [
  { id: 'claude-work', name: 'Claude work', harness: 'claude', models: ['Opus'], isDefault: true },
  { id: 'codex', name: 'Codex', harness: 'codex', models: ['Luna'], isDefault: false },
];
const labels = (items: MenuItem[]) =>
  items.map((i) => (i === '-' ? '-' : i.off ? `(${i.label})` : i.label));
const does = () => ({
  open: vi.fn(),
  act: vi.fn(),
  rename: vi.fn(),
  copy: vi.fn(),
  remove: vi.fn(),
  full: vi.fn(),
});

describe('chatItems', () => {
  it('names no model for a profile with no list of them', () => {
    const d = does();
    const bare = [{ ...profiles[1]!, models: [] }];
    const give = chatItems(row(), { away: false, profiles: bare, shown: true }, d)[0];
    const only = give && give !== '-' ? give.sub?.[0] : undefined;
    const item = only && only !== '-' ? only.sub?.[0] : undefined;
    if (!item || item === '-') throw new Error('no item');
    expect(item.label).toBe('Default, as in the terminal');
    item.run!();
    expect(d.act).toHaveBeenCalledWith('giveTo', { chat: 'a', profile: 'codex', model: undefined });
  });
  it('gives an idle chat to another profile with giveTo', () => {
    const d = does();
    const items = chatItems(row(), { away: false, profiles, shown: true }, d);
    const give = items[0];
    if (!give || give === '-') throw new Error('no item');
    expect(give.label).toBe('Continue with');
    const codex = give.sub?.[1];
    if (codex && codex !== '-') {
      const model = codex.sub?.[1];
      if (model && model !== '-') model.run?.();
    }
    expect(d.act).toHaveBeenCalledWith('giveTo', { chat: 'a', profile: 'codex', model: 'Luna' });
  });
  it('offers Stop for a working chat and keeps Archive off', () => {
    const items = chatItems(
      row({ state: 'working' }),
      { away: false, profiles, shown: false },
      does(),
    );
    expect(labels(items)).toEqual([
      'Open',
      'Open in full view',
      '-',
      '(Continue with)',
      'Stop',
      '-',
      'Pin to top',
      'Mark as unread',
      'Rename',
      'Copy title',
      '(Archive)',
    ]);
  });
  it('offers another AI and waiting at a limit', () => {
    const d = does();
    const items = chatItems(
      row({ state: 'limited', resetsAt: new Date(2026, 11, 31, 23).getTime() }),
      { away: false, profiles, shown: true },
      d,
    );
    expect(labels(items).slice(0, 2)).toEqual(['Give it to', 'Wait until 23:00']);
    const give = items[0];
    if (!give || give === '-') throw new Error('no item');
    const own = give.sub?.[0];
    const other = give.sub?.[1];
    expect(own !== '-' && own?.off).toBe(true);
    if (other && other !== '-') {
      const model = other.sub?.[1];
      if (model && model !== '-') model.run?.();
    }
    expect(d.act).toHaveBeenCalledWith('giveTo', { chat: 'a', profile: 'codex', model: 'Luna' });
  });
  it('cannot wait without a reset time', () => {
    const items = chatItems(
      row({ state: 'limited' }),
      { away: false, profiles, shown: true },
      does(),
    );
    expect(labels(items).join()).not.toContain('Wait');
  });
  it('offers Carry on after a stop and Cancel the wait while waiting', () => {
    const at = { away: false, profiles, shown: true };
    expect(labels(chatItems(row({ state: 'stopped' }), at, does()))).toContain('Carry on');
    expect(labels(chatItems(row({ state: 'waiting' }), at, does()))).toContain('Cancel the wait');
  });
  it('only reads while the Mac is away', () => {
    const items = chatItems(
      row({ state: 'working' }),
      { away: true, profiles, shown: false },
      does(),
    );
    expect(labels(items)).toEqual(['Open', 'Open in full view', '-', 'Copy title']);
  });
  it('offers Unarchive and Delete in the archive', () => {
    const items = chatItems(
      row({ archived: true }),
      { away: false, profiles, shown: true },
      does(),
    );
    expect(labels(items)).toContain('Unarchive');
    expect(labels(items)).toContain('Delete');
  });
  it('picks a taker on another harness', () => {
    expect(taker(row(), profiles)?.id).toBe('codex');
    expect(taker(row(), profiles.slice(0, 1))).toBeUndefined();
  });
});

describe('continue in terminal', () => {
  const chat = { id: 'a', harness: 'claude', state: 'idle' } as ChatRow;
  const at = { away: false, profiles: [], shown: true };
  const named = (items: MenuItem[]) =>
    items.some((i) => i !== '-' && i.label === 'Continue in terminal');
  const does = { open() {}, act() {}, rename() {}, copy() {}, remove() {} };

  it('is offered where the app can, and never for an own address', () => {
    expect(named(chatItems(chat, at, { ...does, terminal() {} }))).toBe(true);
    expect(named(chatItems(chat, at, does))).toBe(false);
    expect(named(chatItems({ ...chat, harness: 'address' }, at, { ...does, terminal() {} }))).toBe(
      false,
    );
  });
});
