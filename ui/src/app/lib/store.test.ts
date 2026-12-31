import { describe, expect, it, vi } from 'vitest';
import { ApiError } from '../../lib/client/client';
import type { Client } from './contract';
import { Store } from './store.svelte';
import { message, row, step, view } from './testing';

function client() {
  let change = () => {};
  const asked: unknown[] = [];
  const state = { rev: 3, away: false, fail: false };
  const c: Client = {
    query: vi.fn(async (name: string, input: unknown) => {
      asked.push([name, input]);
      if (state.fail) throw new Error('The engine is not answering');
      if (name === 'list') return (input as { archived?: boolean }).archived ? [] : [row()];
      if (name === 'folders') return ['~/Lemnos'];
      const after = (input as { after?: number }).after ?? 0;
      return view({
        rev: state.rev,
        messages: after < 1 ? [message()] : [],
        steps: after < state.rev ? [step({ id: `s${state.rev}`, rev: state.rev })] : [],
      });
    }) as Client['query'],
    act: vi.fn(async () => 'b') as unknown as Client['act'],
    onChange: (l) => {
      change = l;
      return () => {};
    },
    device: () => ({ kind: 'mac', away: state.away }),
    profiles: async () => [],
  };
  return { c, asked, state, fire: () => change() };
}

describe('Store', () => {
  it('asks only for what is newer than it holds', async () => {
    const { c, asked, state, fire } = client();
    const store = new Store(c);
    await store.start();
    await store.watch('a');
    state.rev = 8;
    fire();
    await store.idle();
    expect(asked.filter((a) => (a as [string])[0] === 'chat')).toEqual([
      ['chat', { id: 'a' }],
      ['chat', { id: 'a', after: 3 }],
    ]);
    expect(store.views.a?.steps.map((s) => s.id)).toEqual(['s3', 's8']);
    expect(store.views.a?.messages).toHaveLength(1);
  });
  it('asks again at once while there is more, and pages back without touching rev', async () => {
    const { c } = client();
    const asked: unknown[] = [];
    const query = c.query;
    c.query = (async (name: 'chat', input: { id: string; after?: number; before?: string }) => {
      if (name !== 'chat') return query(name as 'list', input as never);
      asked.push(input);
      if (input.before) return view({ rev: 0, steps: [step({ id: 's0', began: 1 })] });
      if (input.after === undefined)
        return view({ rev: 3, older: true, steps: [step({ id: 's9' })] });
      return view({ rev: input.after + 1, more: input.after < 5, steps: [] });
    }) as never;
    const store = new Store(c);
    await store.start();
    await store.watch('a');
    await store.refresh();
    expect(asked).toEqual([
      { id: 'a' },
      { id: 'a', after: 3 },
      { id: 'a', after: 4 },
      { id: 'a', after: 5 },
    ]);
    await store.older('a');
    expect(asked.at(-1)).toEqual({ id: 'a', before: 's9' });
    expect(store.views.a?.rev).toBe(6);
    expect(store.views.a?.steps.map((s) => s.id)).toEqual(['s0', 's9']);
  });
  it('has a phone read a working chat whole now and then, and when it is put away', async () => {
    vi.useFakeTimers();
    const { c } = client();
    const asked: unknown[] = [];
    const query = c.query;
    c.device = () => ({ kind: 'android', away: false, companion: true });
    c.query = (async (name: 'chat' | 'list', input: { id: string; after?: number }) => {
      if (name === 'list') return [row({ state: 'working' })];
      if (name !== 'chat') return query(name as 'list', input as never);
      asked.push(input);
      return view({ chat: row({ state: 'working' }), rev: (input.after ?? 0) + 1 });
    }) as never;
    const store = new Store(c);
    const work = store.start();
    await work;
    await store.watch('a');
    await store.refresh();
    expect(asked.at(-1)).toEqual({ id: 'a', after: 1 });
    vi.setSystemTime(Date.now() + 25_000);
    await store.refresh();
    expect(asked.at(-1)).toEqual({ id: 'a' });
    await store.refresh();
    expect(asked.at(-1)).toHaveProperty('after');
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    await store.idle();
    expect(asked.at(-1)).toEqual({ id: 'a' });
    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
    work.stop();
    vi.useRealTimers();
  });
  it('keeps the draft of a chat that only moved between the two lists', async () => {
    localStorage.clear();
    const { c } = client();
    const query = c.query;
    let archiving = false;
    // Archived after the archive was read and before the list was: in neither.
    c.query = (async (name: 'list', input: never) =>
      name === 'list' && archiving ? [] : query(name, input)) as never;
    const store = new Store(c);
    await store.start();
    store.draft('a', 'half a thought');
    archiving = true;
    await store.refresh();
    expect(store.drafts).toEqual({ a: 'half a thought' });
  });
  it('says what went wrong and can try again', async () => {
    const { c, state } = client();
    state.fail = true;
    const store = new Store(c);
    await store.start();
    expect(store.error).toBe('The engine is not answering');
    state.fail = false;
    await store.refresh();
    expect(store.error).toBe('');
    expect(store.rows).toHaveLength(1);
  });
  it('takes how it stands with the Mac from the session at once, a read under way or not', async () => {
    const { c, state, fire } = client();
    const store = new Store(c);
    await store.start();
    state.away = true;
    fire();
    await store.idle();
    // A read that does not end: a connection that died without a word.
    c.query = (() => new Promise(() => {})) as Client['query'];
    state.away = false;
    fire();
    expect(store.device.away).toBe(false);
    state.away = true;
    fire();
    expect(store.device.away).toBe(true);
  });
  it('does not ask again and again without a pause for what stays unconfirmed', async () => {
    localStorage.clear();
    const { c, fire } = client();
    let asked = 0;
    c.device = () => ({ kind: 'android', away: false, companion: true });
    c.act = (async () => {
      asked++;
      // As the engine's client does: it says to read again, which asks again. Bounded here.
      if (asked < 50) fire();
      throw new ApiError('unconfirmed', 'Not confirmed.');
    }) as Client['act'];
    const store = new Store(c);
    const work = store.start();
    await work;
    await store.send('send', { chat: 'a', text: 'once' });
    await new Promise((r) => setTimeout(r, 50));
    work.stop();
    expect(asked).toBeLessThan(4);
  });
  it('keeps drafts across a restart', () => {
    const { c } = client();
    new Store(c).draft('a', 'half a thought');
    expect(new Store(c).drafts.a).toBe('half a thought');
  });
});
