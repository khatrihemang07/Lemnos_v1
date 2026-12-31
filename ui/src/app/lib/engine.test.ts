import { describe, expect, it, vi } from 'vitest';
import { ApiError, type Client as Link } from '../../lib/client/client';
import { CONTRACT } from '../../modules/chat/types';
import { EngineClient, profilesOf, type Standing } from './engine';

function setup(more: Partial<Standing> = {}) {
  const calls: [string, unknown][] = [];
  const copies: unknown[] = [];
  const state = { fail: null as ApiError | null, contract: CONTRACT };
  const link = {
    call: vi.fn(async (method: string, params: unknown) => {
      calls.push([method, params]);
      if (state.fail) throw state.fail;
      return method === 'module_act' ? { message: 'n1', undo: null } : ['live'];
    }),
    saved: vi.fn(async (_: string, params: unknown) => {
      copies.push(params);
      return { value: ['copy'], at: 1, contract: state.contract };
    }),
  } as unknown as Link;
  const standing: Standing = {
    device: () => ({ kind: 'android', away: false }),
    refusal: () => null,
    savedFirst: () => false,
    companion: () => true,
    lost: vi.fn(),
    reached: vi.fn(),
    unpaired: vi.fn(),
    ...more,
  };
  return { client: new EngineClient(link, standing), calls, copies, state, standing };
}
const away = new ApiError('unreachable', 'Could not reach your Mac.');

describe('EngineClient', () => {
  it('asks and acts through the chat module', async () => {
    const { client, calls } = setup();
    await client.query('list', {});
    expect(await client.act('send', { text: 'hi' })).toBe('n1');
    expect(calls).toEqual([
      ['module_query', { module: 'chat', name: 'list', input: {} }],
      ['module_act', { module: 'chat', name: 'send', input: { text: 'hi' } }],
    ]);
  });
  it('reads the whole saved copy when the Mac does not answer a newer part', async () => {
    const { client, state, copies, standing } = setup();
    state.fail = away;
    expect(await client.query('chat', { id: 'a', after: 9 })).toEqual(['copy']);
    expect(copies).toEqual([{ module: 'chat', name: 'chat', input: { id: 'a' } }]);
    expect(standing.lost).toHaveBeenCalled();
  });
  it('takes a copy read under another contract for none', async () => {
    const { client, state } = setup();
    state.fail = away;
    state.contract = 'other';
    await expect(client.query('list', {})).rejects.toThrow('Could not reach your Mac.');
  });
  it('keeps no copy for the Mac itself', async () => {
    const { client, state, copies } = setup({ companion: () => false });
    state.fail = away;
    await expect(client.query('list', {})).rejects.toThrow();
    expect(copies).toEqual([]);
  });
  it('refuses changes with the reason, and says when one was never sent', async () => {
    const off = setup({ refusal: () => 'Changes are off until your Mac answers.' });
    await expect(off.client.act('stopAll', {})).rejects.toThrow('Changes are off');
    expect(off.calls).toEqual([]);
    const lost = setup();
    lost.state.fail = away;
    await expect(lost.client.act('stopAll', {})).rejects.toThrow('nothing was changed');
  });
  it('reads again after a change that was never confirmed', async () => {
    const { client, state } = setup();
    const heard = vi.fn();
    client.onChange(heard);
    state.fail = new ApiError('unconfirmed', 'Your Mac did not confirm this.');
    await expect(client.act('stopAll', {})).rejects.toThrow('did not confirm');
    expect(heard).toHaveBeenCalled();
  });
  it('listens only to changes that can touch chats', () => {
    const { client } = setup();
    const heard = vi.fn();
    client.onChange(heard);
    client.changed(['money']);
    client.changed(['chat']);
    client.changed(null);
    expect(heard).toHaveBeenCalledTimes(2);
  });
  it('makes profiles of the AI connections', () => {
    expect(
      profilesOf({
        tools: true,
        connections: [
          {
            id: '1',
            name: 'Work',
            target: { kind: 'tool', tool: 'command_code', model: null, token_file: null },
            models: ['a'],
            hasKey: false,
            status: { state: 'working' },
            isDefault: true,
          },
          {
            id: '2',
            name: 'Own',
            target: { kind: 'endpoint', address: 'x', model: 'm' },
            hasKey: true,
            status: { state: 'untested' },
            isDefault: false,
          },
        ],
      }),
    ).toEqual([
      { id: '1', name: 'Work', harness: 'commandCode', models: ['a'], isDefault: true },
      { id: '2', name: 'Own', harness: 'address', models: ['m'], isDefault: false },
    ]);
  });
});
