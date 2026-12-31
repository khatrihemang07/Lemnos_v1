import { describe, expect, it } from 'vitest';
import { FakeClient } from './fake';

const list = (c: FakeClient) => c.query('list', {});
const one = async (c: FakeClient, id: string) => (await list(c)).find((r) => r.id === id)!;

describe('FakeClient', () => {
  it('plays live steps with a growing rev until the run is done', async () => {
    const c = new FakeClient('quiet');
    const id = await c.act('send', { text: 'Tidy my notes' });
    const first = await c.query('chat', { id });
    expect(first.chat.state).toBe('working');
    c.tick(3);
    const next = await c.query('chat', { id, after: first.rev });
    expect(next.rev).toBeGreaterThan(first.rev);
    expect(next.steps.length).toBeGreaterThan(0);
    expect(next.messages.some((m) => m.from === 'user')).toBe(false);
    c.tick(60);
    expect((await one(c, id)).state).toBe('idle');
    expect((await c.query('chat', { id })).runs[0]?.outcome).toBe('done');
  });
  it('lets three work at once and queues the rest', async () => {
    const c = new FakeClient('home');
    const id = await c.act('send', { text: 'A fourth' });
    expect(await one(c, id)).toMatchObject({ state: 'queued', queuePlace: 1 });
    await c.act('stop', { chat: 'page' });
    expect((await one(c, id)).state).toBe('working');
    expect((await one(c, 'page')).state).toBe('stopped');
  });
  it('queues a message behind a working run', async () => {
    const c = new FakeClient('home');
    await c.act('send', { chat: 'invoice', text: 'And one more' });
    c.tick(80);
    const view = await c.query('chat', { id: 'invoice' });
    expect(view.runs.filter((r) => r.outcome === 'done').length).toBeGreaterThanOrEqual(2);
  });
  it('leaves a follow-up message waiting until a run takes it up', async () => {
    const c = new FakeClient('home');
    await c.act('send', { chat: 'invoice', text: 'And one more' });
    const last = async () =>
      (await c.query('chat', { id: 'invoice' })).messages.filter((m) => m.from === 'user').at(-1)!;
    expect((await last()).state).toBe('sent');
    c.tick(80);
    expect((await last()).state).toBe('done');
  });
  it('only sends by itself on giveTo when the chat was stuck', async () => {
    const c = new FakeClient('quiet');
    await c.act('giveTo', { chat: 'notes', profile: 'codex' });
    expect(await one(c, 'notes')).toMatchObject({ state: 'idle', profile: 'codex' });
  });
  it('waits, gives a limited chat to another AI and refuses a new folder', async () => {
    const c = new FakeClient('quiet');
    await c.act('wait', { chat: 'recipes' });
    expect((await one(c, 'recipes')).state).toBe('waiting');
    await c.act('cancelWait', { chat: 'recipes' });
    await c.act('giveTo', { chat: 'recipes', profile: 'claude-work' });
    expect(await one(c, 'recipes')).toMatchObject({ state: 'working', harness: 'claude' });
    await expect(c.act('send', { chat: 'recipes', text: 'x', folder: '~/y' })).rejects.toThrow();
  });
  it('archives, pins, renames and deletes', async () => {
    const c = new FakeClient('quiet');
    await c.act('archive', { chat: 'notes', on: true });
    expect((await c.query('list', { archived: true })).map((r) => r.id)).toEqual(['notes']);
    await c.act('pin', { chat: 'disk', on: true });
    await c.act('rename', { chat: 'disk', title: 'Disk' });
    expect(await one(c, 'disk')).toMatchObject({ pinned: true, title: 'Disk' });
    await c.act('delete', { chat: 'notes' });
    expect(await c.query('list', { archived: true })).toEqual([]);
  });
  it('only reads while the Mac is away', async () => {
    const c = new FakeClient('away');
    expect(c.device().away).toBe(true);
    await expect(c.act('send', { text: 'x' })).rejects.toThrow('away');
  });
});

describe('a long chat', () => {
  it('gives the newest messages and the earlier ones on request, a long one whole', async () => {
    const c = new FakeClient('empty');
    const id = await c.act('send', { text: 'x'.repeat(20_000) });
    c.messagePage = 1;
    for (let i = 0; i < 60; i++) c.tick(1);
    const view = await c.query('chat', { id });
    expect(view.messages).toHaveLength(1);
    expect(view.olderMessages).toBe(true);
    expect(view.chat.stepsWorking).toBe(0);
    const earlier = await c.query('chat', { id, before: view.messages[0]!.id });
    expect(earlier.messages[0]).toMatchObject({ cut: true });
    expect(earlier.olderMessages).toBe(false);
    const whole = await c.query('message', { id: earlier.messages[0]!.id });
    expect(whole.text).toHaveLength(20_000);
  });
});
