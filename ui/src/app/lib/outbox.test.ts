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
  it('takes a send for a repeat only when all of it is the same', async () => {
    const { client, box } = setup(() => new Promise(() => {}));
    const first = { text: 'fix the tests', folder: '~/one', profile: 'p', model: 'm' };
    for (const more of [{}, { folder: '~/two' }, { profile: 'q' }, { model: 'n' }])
      void box.send('send', { ...first, ...more });
    void box.send('giveTo', { chat: 'a', profile: 'p' });
    void box.send('giveTo', { chat: 'a', profile: 'q' });
    expect(client.act).toHaveBeenCalledTimes(6);
    expect(new Set(numbers(client)).size).toBe(6);
  });
  it('ignores a second Carry on or Give it to while one is open, however late', async () => {
    vi.useFakeTimers();
    const { client, box } = setup(async () => {
      throw lost();
    });
    for (const [name, input] of [
      ['carryOn', { chat: 'a' }],
      ['giveTo', { chat: 'b', profile: 'p' }],
    ] as const) {
      await box.send(name, input);
      vi.advanceTimersByTime(60_000);
      expect(await box.send(name, input)).toEqual({ done: false });
    }
    expect(box.list.map((e) => e.name)).toEqual(['carryOn', 'giveTo']);
    expect(client.act).toHaveBeenCalledTimes(2);
    vi.useRealTimers();
  });
  it('holds the same message, sent again later, behind the first under its own number', async () => {
    vi.useFakeTimers();
    let open = true;
    const { client, box } = setup(async () => {
      if (open) throw lost();
      return 'a';
    });
    await box.send('send', input);
    vi.advanceTimersByTime(5000);
    expect(await box.send('send', input)).toEqual({ done: false });
    expect(box.list.map((e) => e.state)).toEqual(['unconfirmed', 'waiting']);
    expect(client.act).toHaveBeenCalledTimes(1);
    // Over a restart too, and it is not asked while the first is open.
    const again = setup(client.act, localStorage);
    expect(again.box.list.map((e) => e.state)).toEqual(['unconfirmed', 'waiting']);
    client.act.mockClear();
    await again.box.replay();
    expect(client.act).toHaveBeenCalledTimes(1);
    open = false;
    client.act.mockClear();
    await again.box.replay();
    expect(again.box.list).toEqual([]);
    expect(new Set(client.act.mock.calls.map((c) => c[2])).size).toBe(2);
    vi.useRealTimers();
  });
  it('sends the one behind as soon as the first is answered', async () => {
    vi.useFakeTimers();
    const answers: ((id: string) => void)[] = [];
    const { client, box } = setup(() => new Promise((r) => answers.push(r)));
    const first = box.send('send', input);
    vi.advanceTimersByTime(5000);
    void box.send('send', input);
    answers[0]!('a');
    await first;
    expect(client.act).toHaveBeenCalledTimes(2);
    answers[1]!('a');
    await vi.waitFor(() => expect(box.list).toEqual([]));
    vi.useRealTimers();
  });
  it('asks nothing twice when two askings of all run at once', async () => {
    let held = true;
    const { client, box } = setup(async () => {
      if (held) throw lost();
      return 'a';
    });
    await box.send('send', input);
    await box.send('send', { chat: 'a', text: 'two' });
    held = false;
    client.act.mockClear();
    await Promise.all([box.replay(), box.replay()]);
    expect(client.act).toHaveBeenCalledTimes(2);
    expect(box.sent).toHaveLength(2);
  });
  it('leaves what is open where the Mac no longer knows the device', async () => {
    let step = 0;
    const { box } = setup(async () => {
      if (step++ === 0) throw lost();
      throw new ApiError('not_paired', 'Not paired.');
    });
    await box.send('send', input);
    await box.replay();
    // Removal erases it, and says so.
    expect(box.list).toHaveLength(1);
  });
  it('says when it could not be saved on the device', async () => {
    const full = {
      getItem: () => null,
      setItem: () => {
        throw new Error('full');
      },
      removeItem: () => {},
    } as unknown as Storage;
    const { box } = setup(() => new Promise(() => {}), full);
    const told = vi.fn();
    box.onunsaved = told;
    void box.send('send', input);
    expect(told).toHaveBeenCalled();
  });
});
