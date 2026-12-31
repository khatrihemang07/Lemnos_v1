import { describe, expect, it, vi } from 'vitest';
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
  it('keeps drafts across a restart', () => {
    const { c } = client();
    new Store(c).draft('a', 'half a thought');
    expect(new Store(c).drafts.a).toBe('half a thought');
  });
});
