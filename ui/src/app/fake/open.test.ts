// Tools that stay open: questions, messages sent in mid-work, and closing.
import { describe, expect, it } from 'vitest';
import { turns } from '../lib/conversation';
import { FakeClient } from './fake';

const one = async (c: FakeClient, id: string) =>
  (await c.query('list', {})).find((r) => r.id === id)!;
const view = (c: FakeClient, id: string) => c.query('chat', { id });
const lastSaid = async (c: FakeClient, id: string) =>
  (await view(c, id)).messages.filter((m) => m.from === 'user').at(-1)!;

describe('a question from the AI', () => {
  it('holds the work until answered, then leaves one line', async () => {
    const c = new FakeClient('empty');
    const id = await c.act('send', { text: 'Tea or coffee?' });
    c.tick(5);
    const asked = await one(c, id);
    expect(asked.state).toBe('working');
    expect(asked.asks!.questions[0]!.question).toBe('Tea or coffee?');
    c.tick(60);
    expect((await one(c, id)).state).toBe('working');
    await c.act('answer', { chat: id, id: asked.asks!.id, answers: [['Coffee']] });
    expect((await one(c, id)).asks).toBeUndefined();
    const step = (await view(c, id)).steps.find((s) => s.key.startsWith('ask:'))!;
    expect(step.label).toBe('Tea or coffee? Coffee');
    await expect(
      c.act('answer', { chat: id, id: asked.asks!.id, answers: [['Tea']] }),
    ).rejects.toThrow('already been answered');
    c.tick(60);
    expect((await one(c, id)).state).toBe('idle');
  });
  it('ends with the run when stopped', async () => {
    const c = new FakeClient('asks');
    await c.act('stop', { chat: 'breakfast' });
    expect((await one(c, 'breakfast')).asks).toBeUndefined();
    const { steps } = await view(c, 'breakfast');
    expect(steps.some((s) => s.label.endsWith('Not answered'))).toBe(true);
  });
});

describe('a message sent while it works', () => {
  it('goes into the run at once and is taken in at the next step', async () => {
    const c = new FakeClient('home');
    await c.act('send', { chat: 'invoice', text: 'And one more' });
    const sent = await lastSaid(c, 'invoice');
    const run = (await view(c, 'invoice')).runs.at(-1)!;
    expect(sent).toMatchObject({ state: 'sent', run: run.id });
    expect(sent.at).toBeGreaterThan(run.began);
    c.tick(6);
    expect((await lastSaid(c, 'invoice')).state).toBe('done');
    c.tick(80);
    expect((await view(c, 'invoice')).runs.at(-1)!.id).toBe(run.id);
  });
  it('waits for the end where the tool cannot take it, or it names a skill', async () => {
    const c = new FakeClient('home');
    await c.act('send', { chat: 'disk', text: 'And one more' });
    expect(await lastSaid(c, 'disk')).toMatchObject({ state: 'sent' });
    expect((await lastSaid(c, 'disk')).run).toBeUndefined();
    await c.act('send', { chat: 'invoice', text: '/tdd this', skill: 'tdd' });
    expect((await lastSaid(c, 'invoice')).run).toBeUndefined();
    c.tick(100);
    expect((await lastSaid(c, 'disk')).state).toBe('done');
  });
});

describe('a tool kept open', () => {
  it('stays open after its turn and after stop, until closed', async () => {
    const c = new FakeClient('quiet');
    expect((await one(c, 'page')).open).toBe(true);
    await c.act('close', { chat: 'page' });
    expect((await one(c, 'page')).open).toBe(false);
    const id = await c.act('send', { text: 'Tidy' });
    await c.act('stop', { chat: id });
    expect((await one(c, id)).open).toBe(true);
  });
  it('closes by itself after ten quiet minutes, and keeps three at most', async () => {
    const c = new FakeClient('quiet');
    c.tick(601);
    expect((await c.query('list', {})).filter((r) => r.open)).toHaveLength(0);
    for (const text of ['a', 'b', 'c', 'd']) {
      await c.act('send', { text });
      c.tick(30);
    }
    expect((await c.query('list', {})).filter((r) => r.open)).toHaveLength(3);
  });
});

describe('work the tool begins by itself', () => {
  it('is a run with no message, saying why', async () => {
    const c = new FakeClient('empty');
    const id = await c.act('send', { text: 'Start it and wake me' });
    c.tick(200);
    const { messages, runs } = await view(c, id);
    const own = runs.at(-1)!;
    expect(own.why).toBe('A background job ended: Sleep, then say ready');
    expect(own.outcome).toBe('done');
    expect(messages.filter((m) => m.from === 'user')).toHaveLength(1);
    const said = turns(await view(c, id)).filter((t) => t.why);
    expect(said).toHaveLength(1);
    expect(said[0]!.message?.run).toBe(own.id);
  });
});
