// While the page cannot be seen (a phone's app left behind, a window minimised or covered, a
// hidden tab) it reads nothing and no clock runs; shown again, it reads once.
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { createClient } from '../../lib/client/client';
import { fakeTransport, type Options } from '../fake/transport';
import { Store } from '../lib/store.svelte';
import Root from '../Root.svelte';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const PHONE = { platform: 'android', role: 'companion', engineName: 'Sam’s MacBook' } as const;
const see = (state: 'hidden' | 'visible') => {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(state);
  document.dispatchEvent(new Event('visibilitychange'));
};
const pause = (ms = 50) => new Promise((r) => setTimeout(r, ms));
function open(options: Options = {}) {
  const fake = fakeTransport({ mode: 'home', ...options });
  render(Root, { client: createClient(fake.transport), host: fake.transport.host });
  return fake;
}
const ready = () => screen.findAllByText('Invoice totals are off');
const go = (name: RegExp) =>
  fireEvent.click(
    within(screen.getByRole('navigation', { name: 'Places' })).getByRole('button', { name }),
  );
const row = (title: string) =>
  [...document.querySelectorAll<HTMLElement>('[data-chat]')].find((r) =>
    r.textContent?.includes(title),
  )!;

describe('a page that cannot be seen', () => {
  for (const [name, options] of [
    ['phone', { device: PHONE }],
    ['Mac window', { host: true }],
    ['browser tab', { device: { ...PHONE, platform: 'web' } }],
  ] as const) {
    it(`reads nothing however much changes, and once when shown: ${name}`, async () => {
      const fake = open(options);
      await ready();
      await fireEvent.click(row('A page for my reading list'));
      await pause();
      see('hidden');
      await pause();
      fake.calls.length = 0;
      for (let i = 0; i < 20; i++) {
        fake.chats.tick();
        fake.tell(['chat']);
        fake.tell();
        await pause(1);
      }
      expect(fake.calls.filter((c) => c[0] !== 'shown')).toEqual([]);
      see('visible');
      await pause(100);
      const of = (method: string) => fake.calls.filter((c) => c[0] === method).length;
      expect(of('engine_info')).toBeGreaterThan(0);
      expect(of('engine_info')).toBeLessThan(3);
      const lists = fake.calls.filter(
        (c) => c[0] === 'module_query' && JSON.stringify(c[1]).includes('"list","input":{}'),
      );
      expect(lists.length).toBeGreaterThan(0);
      expect(lists.length).toBeLessThan(4);
    });
  }

  it('reads nothing on Activity or Settings either', async () => {
    const fake = open({ device: PHONE });
    await ready();
    for (const place of [/Activity/, /Settings/]) {
      await go(place);
      await pause();
      see('hidden');
      await pause();
      fake.calls.length = 0;
      for (let i = 0; i < 10; i++) fake.tell(['chat']);
      await pause();
      expect(fake.calls).toEqual([]);
      see('visible');
      await pause();
    }
  });

  it('runs no clock: a step’s seconds stand still', async () => {
    vi.useFakeTimers();
    const fake = fakeTransport({ mode: 'home' });
    const { EngineClient } = await import('../lib/engine');
    const client = new EngineClient(createClient(fake.transport), {
      device: () => ({ kind: 'android', away: false, companion: true }),
      refusal: () => null,
      savedFirst: () => false,
      saw() {},
      companion: () => true,
      lost() {},
      reached() {},
      unpaired() {},
    });
    const store = new Store(client);
    const work = store.start();
    await vi.advanceTimersByTimeAsync(10);
    see('hidden');
    await vi.advanceTimersByTimeAsync(10);
    const stood = store.now;
    fake.calls.length = 0;
    await vi.advanceTimersByTimeAsync(60_000);
    expect(store.now).toBe(stood);
    expect(vi.getTimerCount()).toBe(0);
    expect(fake.calls).toEqual([]);
    see('visible');
    expect(store.now).toBeGreaterThan(stood);
    work.stop();
  });

  it('holds its animations', async () => {
    open({ device: PHONE });
    await ready();
    see('hidden');
    await vi.waitFor(() => expect(document.documentElement.dataset.unseen).toBe(''));
    see('visible');
    await vi.waitFor(() => expect(document.documentElement.dataset.unseen).toBeUndefined());
  });

  it('counts the chat it stands on as seen only when shown again', async () => {
    const fake = open({ device: PHONE, mode: 'quiet' });
    await ready();
    await fireEvent.click(row('Notes from the talk'));
    await pause();
    see('hidden');
    await pause();
    // Its run ends while away from it: unread on the Mac, and a notice in the shade.
    await fake.chats.act('read', { chat: 'notes', on: false });
    await pause();
    const reads = () =>
      fake.calls.filter((c) => c[0] === 'module_act' && JSON.stringify(c[1]).includes('"read"'));
    fake.calls.length = 0;
    await pause();
    expect(reads()).toEqual([]);
    see('visible');
    await vi.waitFor(() => expect(reads()).toHaveLength(1));
  });
});

describe('a phone the Mac removed', () => {
  for (const place of [/Home/, /Chat/, /Activity/, /Analysis/, /Settings/]) {
    it(`asks to be connected at once, on ${place.source}`, async () => {
      const fake = open({ device: PHONE });
      await ready();
      await go(place);
      await pause();
      Object.assign(fake.device, { role: 'none', removed: true, canPair: true });
      fake.tell();
      expect(await screen.findByText(/This device was removed from/)).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Scan the code' })).toBeTruthy();
      expect(screen.queryByRole('navigation', { name: 'Places' })).toBeNull();
    });
  }
  it('asks as soon as it is shown, where it was removed while hidden', async () => {
    const fake = open({ device: PHONE });
    await ready();
    see('hidden');
    Object.assign(fake.device, { role: 'none', removed: true, canPair: true });
    fake.tell();
    see('visible');
    expect(await screen.findByText(/This device was removed from/)).toBeTruthy();
  });
});
