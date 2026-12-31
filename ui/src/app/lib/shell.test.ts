import { describe, expect, it, vi } from 'vitest';
import { ApiError } from '../../lib/client/client';
import { FakeClient } from '../fake/fake';
import type { MenuItem } from './contract';
import { type Prefs, Shell } from './shell.svelte';

const prefs = { settings: { askBeforeStop: false }, set: async () => {} } as unknown as Prefs;
const REFUSED = 'Not now.';

async function refusing() {
  localStorage.clear();
  const client = new FakeClient('home', 'browser');
  const shell = new Shell(client, false, prefs);
  await shell.store.refresh();
  const act = vi.spyOn(client, 'act').mockRejectedValue(new Error(REFUSED));
  return { shell, act };
}
const pick = (items: MenuItem[], label: string): Exclude<MenuItem, '-'> | undefined => {
  for (const i of items) {
    if (i === '-') continue;
    if (i.label === label) return i;
    const found = i.sub && pick(i.sub, label);
    if (found) return found;
  }
  return undefined;
};
const settled = () => new Promise((r) => setTimeout(r, 20));

describe('an act that is refused', () => {
  it('is not reported as given', async () => {
    const { shell, act } = await refusing();
    const row = shell.store.rows.find((r) => r.state === 'limited')!;
    await shell.give(row.id);
    expect(act).toHaveBeenCalled();
    expect(shell.toast?.text).toBe(REFUSED);
  });

  it('is not reported as stopped', async () => {
    const { shell } = await refusing();
    const row = shell.store.rows.find((r) => r.state !== 'working')!;
    shell.stop(row.id);
    await settled();
    expect(shell.toast?.text).toBe(REFUSED);
  });

  it('is not reported as archived or given from the menu', async () => {
    const { shell } = await refusing();
    const row = shell.store.rows.find((r) => r.state === 'idle')!;
    shell.openId = row.id;
    pick(shell.items(row, true), 'Archive')!.run!();
    await settled();
    expect(shell.toast?.text).toBe(REFUSED);
    expect(shell.openId).toBe(row.id);
    const to = pick(shell.items(row, true), 'Continue with')!.sub!.at(-1) as Exclude<MenuItem, '-'>;
    (to.sub![0] as Exclude<MenuItem, '-'>).run!();
    await settled();
    expect(shell.toast?.text).toBe(REFUSED);
  });
});

async function paired() {
  localStorage.clear();
  const client = new FakeClient('home', 'android');
  client.device = () => ({ kind: 'android', away: false, companion: true });
  const shell = new Shell(client, true, prefs);
  await shell.store.refresh();
  return { shell, client };
}
/** A chat at rest, one the pretend engine can delete. */
const idle = (shell: Shell) => [...shell.store.rows].reverse().find((r) => r.state === 'idle')!.id;
const lose = () => Promise.reject(new ApiError('unconfirmed', 'Not confirmed.'));

describe('a chat deleted on the Mac', () => {
  it('gives the words of an unconfirmed send to a new chat’s box, and says why', async () => {
    const { shell, client } = await paired();
    const act = vi.spyOn(client, 'act').mockImplementation(lose);
    const gone = idle(shell);
    shell.openId = gone;
    shell.store.draft('new', 'already here');
    await shell.send('chat', 'for the dead');
    act.mockRestore();
    await client.act('delete', { chat: gone });
    vi.spyOn(client, 'act').mockRejectedValue(new ApiError('not_found', 'That chat is gone.'));
    await shell.store.refresh();
    await vi.waitFor(() => expect(shell.store.outbox.list).toEqual([]));
    expect(shell.store.drafts).toEqual({ new: 'already here\nfor the dead' });
    expect(shell.store.unsent.new).toMatch(/deleted/);
    expect(shell.toast?.text).toMatch(/deleted/);
  });
  it('gives what stood in its box to a new chat’s, also after a restart', async () => {
    const { shell, client } = await paired();
    const gone = idle(shell);
    shell.store.draft(gone, 'half a thought');
    await client.act('delete', { chat: gone });
    const later = new Shell(client, true, prefs);
    await later.store.refresh();
    expect(later.store.drafts).toEqual({ new: 'half a thought' });
    expect(later.store.unsent.new).toMatch(/deleted/);
    expect(later.toast?.text).toMatch(/deleted/);
  });
  it('takes along what is typed or refused there after it has gone', async () => {
    const { shell, client } = await paired();
    const gone = idle(shell);
    shell.openId = gone;
    await client.act('delete', { chat: gone });
    await shell.store.refresh();
    vi.spyOn(client, 'act').mockRejectedValue(new ApiError('not_found', 'That chat is gone.'));
    await shell.send('chat', 'too late');
    await vi.waitFor(() => expect(shell.store.drafts).toEqual({ new: 'too late' }));
  });
  it('takes its box along where the user deletes it here', async () => {
    const { shell, client } = await paired();
    const gone = idle(shell);
    await client.act('archive', { chat: gone, on: true });
    await shell.store.refresh();
    shell.store.draft(gone, 'half a thought');
    pick(shell.items(shell.store.row(gone)!, false), 'Delete')!.run!();
    shell.ask!.run('');
    await settled();
    expect(shell.store.row(gone)).toBeUndefined();
    expect(shell.store.drafts).toEqual({});
  });
});

describe('words typed', () => {
  it('are not replaced by an example', async () => {
    const { shell } = await paired();
    shell.store.draft('new', 'mine');
    shell.example('Try this');
    expect(shell.store.drafts.new).toBe('mine\nTry this');
  });
  it('are said to be unsafe where the device cannot save them', async () => {
    const { shell } = await paired();
    const full = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('full');
    });
    shell.store.draft('new', 'a');
    expect(shell.toast?.text).toMatch(/cannot save/);
    full.mockRestore();
  });
  it('are guarded against a reload of a browser, which keeps none', async () => {
    const { shell, client } = await paired();
    client.device = () => ({ kind: 'browser', away: false, companion: true });
    expect(shell.unsaved).toBe(false);
    shell.store.draft('new', 'a');
    expect(shell.unsaved).toBe(true);
    client.device = () => ({ kind: 'android', away: false, companion: true });
    expect(shell.unsaved).toBe(false);
  });
});

describe('Home’s line', () => {
  it('keeps what is typed over a quit, and is taken for no chat’s box', async () => {
    const { shell, client } = await paired();
    shell.find = 'half a question';
    const later = new Shell(client, false, prefs);
    expect(later.find).toBe('half a question');
    await later.store.refresh();
    expect(later.find).toBe('half a question');
    expect(later.store.drafts.new).toBeUndefined();
    later.find = '';
    expect(new Shell(client, false, prefs).find).toBe('');
  });
});
