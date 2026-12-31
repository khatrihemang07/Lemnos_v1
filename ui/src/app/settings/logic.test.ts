import { describe, expect, it } from 'vitest';
import {
  accountLine,
  countdown,
  findSettings,
  noticeSummary,
  profileProblems,
  summaryOf,
} from './logic';

describe('find a setting', () => {
  it('offers Mac access only in the Mac app', () => {
    expect(findSettings('full disk', false, 'mac').map((h) => h.row)).toEqual(['macAccess']);
    expect(findSettings('full disk', false, 'browser')).toEqual([]);
    expect(findSettings('full disk', true, 'android')).toEqual([]);
  });

  it('finds by name and by other words', () => {
    expect(findSettings('dark', false).map((h) => h.row)).toEqual(['theme']);
    expect(findSettings('quiet', false).map((h) => h.row)).toEqual(['quiet']);
    expect(findSettings('erase', false)[0]).toMatchObject({ section: 'data', row: 'wipe' });
    expect(findSettings('', false)).toEqual([]);
  });
  it('leaves shortcuts and the dock out on a phone', () => {
    expect(findSettings('shortcut', true)).toEqual([]);
    expect(findSettings('rail', true)).toEqual([]);
    expect(findSettings('rail', false).map((h) => h.row)).toEqual(['nav']);
  });
  it('leaves out in a browser what only the Mac has', () => {
    expect(findSettings('login', false, 'browser')).toEqual([]);
    expect(findSettings('login', false, 'mac').map((h) => h.row)).toEqual(['openAtLogin']);
  });
});

describe('notices', () => {
  it('are found only where the row is', () => {
    expect(findSettings('quiet', false, 'browser')).toEqual([]);
    expect(findSettings('noise', false, 'browser')).toEqual([]);
    expect(findSettings('sound', false, 'mac').map((h) => h.row)).toEqual(['soundWhenDone']);
    expect(findSettings('sound', true, 'android')).toEqual([]);
    expect(findSettings('quiet', true, 'android').map((h) => h.row)).toEqual(['quiet']);
  });
  it('show their state in the list', () => {
    const s = { notifyDone: true, notifyNeeds: true, notifyFailed: true, quietHours: false };
    const at = { on: true, permission: 'granted', restricted: false, exempt: false } as const;
    expect(noticeSummary('browser', null, s)).toBe('Mac and phone apps');
    expect(noticeSummary('mac', null, s)).toBe('');
    expect(noticeSummary('mac', { ...at, on: false }, s)).toBe('Off on this Mac');
    expect(noticeSummary('android', { ...at, on: false }, s)).toBe('Off on this phone');
    expect(noticeSummary('android', at, s)).toBe('All on');
    expect(noticeSummary('android', { ...at, permission: 'denied' }, s)).toBe(
      'Held back by the system',
    );
    expect(noticeSummary('android', { ...at, restricted: true, exempt: false }, s)).toBe(
      'Held back by the system',
    );
    expect(noticeSummary('mac', { ...at, permission: 'prompt' }, s)).toBe('Not allowed yet');
    expect(noticeSummary('mac', { ...at, permission: 'unavailable' }, s)).toBe(
      'Not available here',
    );
  });
});

describe('profiles', () => {
  const form = {
    harness: 'claude' as const,
    name: 'School',
    account: 'own' as const,
    path: '',
    url: '',
    key: '',
  };
  it('wants a name that is not used', () => {
    expect(profileProblems(form, [])).toEqual({});
    expect(profileProblems({ ...form, name: ' ' }, [])).toEqual({ name: 'Give it a name.' });
    expect(profileProblems(form, ['school'])).toEqual({ name: 'That name is already used.' });
  });
  it('wants a path for a second account', () => {
    expect(profileProblems({ ...form, account: 'token' }, [])).toEqual({
      path: 'Say where the file is.',
    });
    expect(profileProblems({ ...form, account: 'folder' }, [])).toEqual({
      path: 'Say where the folder is.',
    });
  });
  it('wants an address for your own, and no key', () => {
    expect(profileProblems({ ...form, harness: 'address' }, [])).toEqual({
      url: 'Start with https:// or http://',
    });
  });
  it('says which account is used', () => {
    expect(accountLine({ kind: 'tool', tool: 'claude', model: null, token_file: null })).toBe(
      "This Mac's sign-in",
    );
    expect(accountLine({ kind: 'tool', tool: 'claude', model: null, token_file: '~/t' })).toBe(
      'Token file ~/t',
    );
    expect(
      accountLine({
        kind: 'tool',
        tool: 'claude',
        model: null,
        token_file: null,
        config_folder: '~/c',
      }),
    ).toBe('Config folder ~/c');
    expect(accountLine({ kind: 'endpoint', address: 'https://x.test/v1', model: '' })).toBe(
      'https://x.test/v1, answers only',
    );
  });
});

describe('pairing countdown', () => {
  it('counts down two minutes and ends', () => {
    expect(countdown(120)).toBe('Works for 2:00');
    expect(countdown(5)).toBe('Works for 0:05');
    expect(countdown(0)).toBe('This code has ended. Get a new one.');
  });
});

describe('section summaries', () => {
  it('shows the state of notifications', () => {
    const s = { notifyDone: true, notifyNeeds: true, notifyFailed: false, quietHours: true };
    expect(summaryOf.notify(s)).toBe('2 of 3 on, quiet at night');
    expect(summaryOf.notify({ ...s, notifyDone: false, notifyNeeds: false })).toBe('All off');
  });
});
