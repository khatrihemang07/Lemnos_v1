import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../../lib/client/client';
import { Outbox } from './outbox.svelte';

type Act = (name: string, input: unknown, request?: string) => Promise<unknown>;
const lost = () => new ApiError('unconfirmed', 'Your Mac did not confirm this.');
const unsent = () => new ApiError('unreachable', 'Your Mac did not answer.');
const input = { chat: 'a', text: 'once' };

function setup(act: Act, store: Storage = localStorage) {
  const client = { act: vi.fn(act) };
  return { client, box: new Outbox(client as never, store) };
}
const numbers = (client: { act: ReturnType<typeof vi.fn> }) =>
  client.act.mock.calls.map((c) => c[2]);

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
});

describe('Outbox', () => {
  it('asks again under the same number until the Mac says', async () => {
    let answers = 0;
    const { client, box } = setup(async () => {
      if (answers++ < 2) throw lost();
      return 'a';
    });
    expect(await box.send('send', input)).toEqual({ done: false });
    expect(box.list).toMatchObject([{ state: 'unconfirmed', input }]);
    await box.replay();
    expect(box.list).toHaveLength(1);
    const sent = vi.fn();
    box.onsent = sent;
    await box.replay();
    expect(box.list).toEqual([]);
    expect(sent).toHaveBeenCalledWith(expect.objectContaining({ input }), 'a');
    expect(new Set(numbers(client)).size).toBe(1);
    expect(numbers(client)[0]).toMatch(/^[0-9a-f]{32}$/);
  });
  it('keeps number and text over a restart', async () => {
    const first = setup(async () => {
      throw lost();
    });
    await first.box.send('send', input);
    const second = setup(async () => 'a');
    expect(second.box.list).toMatchObject([{ input, state: 'unconfirmed' }]);
    await second.box.replay();
    expect(numbers(second.client)).toEqual(numbers(first.client));
    expect(setup(async () => 'a').box.list).toEqual([]);
  });
  it('keeps one that was still going when the app closed', async () => {
    const first = setup(() => new Promise(() => {}));
    void first.box.send('send', input);
    expect(setup(async () => 'a').box.list).toMatchObject([{ input }]);
  });
  it('keeps a browser’s over a reload of the tab alone, and clears it once settled', async () => {
    const lose = async () => {
      throw lost();
    };
    await setup(lose, sessionStorage).box.send('send', input);
    expect(JSON.stringify({ ...localStorage })).not.toContain('once');
    const reloaded = setup(async () => 'a', sessionStorage);
    expect(reloaded.box.list).toMatchObject([{ input }]);
    await reloaded.box.replay();
    expect(sessionStorage.getItem('lemnos.outbox')).toBeNull();
  });
  it('never takes a second number for the same while the first is open', async () => {
    let answer = (_: string) => {};
    const { client, box } = setup(() => new Promise((r) => (answer = r)));
    const first = box.send('send', input);
    expect(await box.send('send', input)).toEqual({ done: false });
    void box.replay();
    expect(client.act).toHaveBeenCalledTimes(1);
    answer('a');
    expect(await first).toEqual({ done: true, answer: 'a' });
  });
  it('gives up only what never left, or what the Mac will not take', async () => {
    const never = setup(async () => {
      throw unsent();
    });
    await expect(never.box.send('send', input)).rejects.toThrow('did not answer');
    expect(never.box.list).toEqual([]);
    let step = 0;
    const { box } = setup(async () => {
      if (step++ === 0) throw lost();
      if (step === 2) throw unsent();
      throw new ApiError('not_found', 'That chat is gone.');
    });
    await box.send('send', input);
    const refused = vi.fn();
    box.onrefused = refused;
    await box.replay();
    expect(box.list).toHaveLength(1);
    await box.replay();
    expect(box.list).toEqual([]);
    expect(refused).toHaveBeenCalledWith(expect.objectContaining({ input }), 'That chat is gone.');
  });
  it('does not ask for one the Mac has long forgotten', async () => {
    const { client, box } = setup(async () => {
      throw lost();
    });
    await box.send('send', input);
    vi.useFakeTimers({ now: Date.now() + 7 * 86_400_000 });
    const refused = vi.fn();
    box.onrefused = refused;
    await box.replay();
    vi.useRealTimers();
    expect(client.act).toHaveBeenCalledTimes(1);
    expect(box.list).toEqual([]);
    expect(refused.mock.calls[0]![1]).toMatch(/Check the chat/);
  });
});
