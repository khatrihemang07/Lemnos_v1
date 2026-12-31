import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createClient } from '../lib/client/client';
import { fakeTransport, type Options } from './fake/transport';
import Root from './Root.svelte';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});

const PHONE = { platform: 'android', role: 'companion', engineName: 'Sam’s MacBook' } as const;
const MAC: Options = { host: true };

function open(options: Options = {}, before: (fake: Fake) => void = () => {}) {
  const fake = fakeTransport({ mode: 'quiet', ...options });
  before(fake);
  render(Root, { client: createClient(fake.transport), host: fake.transport.host });
  const shell = { handleBack: () => window.lemnos!.handleBack() };
  return { fake, shell };
}
type Fake = ReturnType<typeof fakeTransport>;
const ready = () => screen.findAllByText('Invoice totals are off');
const go = (name: string) =>
  fireEvent.click(
    within(screen.getByRole('navigation', { name: 'Places' })).getByRole('button', {
      name: new RegExp(name),
    }),
  );
const shown = (fake: Fake) => fake.notices.shown.at(-1);
const openRow = async () => fireEvent.click((await ready())[0]!);
const settings = async () => {
  await ready();
  await go('Settings');
  await fireEvent.click(await screen.findByRole('button', { name: /^Notifications/ }));
};
const visibility = (state: 'hidden' | 'visible') => {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(state);
  document.dispatchEvent(new Event('visibilitychange'));
};

describe('the chat on screen', () => {
  for (const [name, options] of [
    ['Mac', MAC],
    ['phone', { device: PHONE }],
  ] as const) {
    it(`is said on every navigation on a ${name}, and none while hidden`, async () => {
      const { fake, shell } = open(options);
      await ready();
      expect(shown(fake)).toBeNull();
      await openRow();
      await vi.waitFor(() => expect(shown(fake)).toEqual(expect.any(String)));
      const chat = shown(fake);
      visibility('hidden');
      await vi.waitFor(() => expect(shown(fake)).toBeNull());
      visibility('visible');
      await vi.waitFor(() => expect(shown(fake)).toBe(chat));
      shell.handleBack();
      await vi.waitFor(() => expect(shown(fake)).toBeNull());
      vi.restoreAllMocks();
    });
  }
});

describe('opening from a notice', () => {
  const chatOf = async (fake: Fake) => (await fake.chats.query('list', {}))[1]!;
  for (const [name, options] of [
    ['Mac', MAC],
    ['phone', { device: PHONE }],
  ] as const) {
    it(`lands in the chat, and Back leads home, on a ${name}`, async () => {
      const { fake, shell } = open(options);
      await ready();
      await go('Settings');
      const chat = await chatOf(fake);
      fake.notices.tap(chat.id);
      await vi.waitFor(() => expect(shown(fake)).toBe(chat.id));
      // Taken, so it is not opened again.
      expect(fake.notices.tapped).toBeNull();
      expect(shell.handleBack()).toBe(true);
      await vi.waitFor(() => expect(shown(fake)).toBeNull());
      expect(window.lemnos!.handleBack()).toBe(false);
    });

    it(`opens the chat the app was started for, on a ${name}`, async () => {
      const id = (await chatOf(fakeTransport({ mode: 'quiet' }))).id;
      const { fake, shell } = open(options, (f) => {
        f.notices.tapped = id;
      });
      await vi.waitFor(() => expect(shown(fake)).toBe(id));
      shell.handleBack();
      await vi.waitFor(() => expect(shown(fake)).toBeNull());
    });
  }
});

describe('a tapped notice for a chat that is not there', () => {
  const home = () =>
    within(screen.getByRole('navigation', { name: 'Places' }))
      .getByRole('button', { name: /Home/ })
      .getAttribute('aria-current');

  it('only goes Home', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    await go('Settings');
    fake.notices.tap('');
    await vi.waitFor(() => expect(home()).toBeTruthy());
    expect(shown(fake)).toBeNull();
    expect(window.lemnos!.handleBack()).toBe(false);
  });

  it('stays Home where the app was started by it and would open the last chat', async () => {
    const { fake } = open({ device: PHONE, settings: { openFirst: 'lastChat' } }, (f) => {
      f.notices.tapped = '';
    });
    await ready();
    await new Promise((r) => setTimeout(r, 30));
    expect(shown(fake)).toBeNull();
  });
});

describe('the Notifications section', () => {
  const rows = () =>
    [...document.querySelectorAll('[data-row]')].map((e) => (e as HTMLElement).dataset.row);
  const device = (name: RegExp) => screen.getByRole('switch', { name });

  it('has this device’s switch first, then what every device is told', async () => {
    const { fake } = open(MAC);
    await settings();
    expect(rows()).toEqual(['notices', 'notifyDone', 'notifyNeeds', 'notifyFailed', 'quiet']);
    expect(screen.getByText(/apply on every device/)).toBeTruthy();
    const own = device(/^Notifications on this Mac/);
    expect(own.getAttribute('aria-checked')).toBe('false');
    expect(screen.getByRole('button', { name: /^Notifications/ }).textContent).toContain(
      'Off on this Mac',
    );
    await fireEvent.click(own);
    await vi.waitFor(() => expect(own.getAttribute('aria-checked')).toBe('true'));
    expect(fake.notices.set).toEqual([true]);
    await vi.waitFor(() =>
      expect(screen.getByRole('button', { name: /^Notifications/ }).textContent).toContain(
        'All on',
      ),
    );
    await fireEvent.click(screen.getByRole('switch', { name: 'When a task fails' }));
    await vi.waitFor(() =>
      expect(fake.calls).toContainEqual(['settings_set', { patch: { notifyFailed: false } }]),
    );
  });

  it('tells a phone’s cost, and that blocked notices are allowed in its settings', async () => {
    const { fake } = open({ device: PHONE }, (f) => {
      f.notices.answer = 'denied';
    });
    await settings();
    expect(screen.getByText(/Listening.*battery/)).toBeTruthy();
    expect(screen.queryByText(/system holds notices back/i)).toBeNull();
    await fireEvent.click(device(/^Notifications on this phone/));
    await screen.findByText(/system holds notices back/i);
    expect(fake.notices.opens).toEqual([]);
    await fireEvent.click(screen.getByRole('button', { name: 'Open notification settings' }));
    expect(fake.notices.opens).toEqual([false]);
  });

  it('says when the phone restricts it, and reads again on a change', async () => {
    const { fake } = open({ device: PHONE });
    await settings();
    fake.notices.status = { on: true, permission: 'granted', restricted: true, exempt: false };
    fake.notices.changed();
    await screen.findByText(/system holds notices back/i);
    await fireEvent.click(screen.getByRole('button', { name: 'Open app settings' }));
    expect(fake.notices.opens).toEqual([true]);
    fake.notices.status = { on: true, permission: 'granted', restricted: false, exempt: false };
    fake.notices.changed();
    await vi.waitFor(() => expect(screen.queryByText(/system holds notices back/i)).toBeNull());
  });

  const paused = /may pause Lemnos while its screen is off, so news can come late/;
  const asleep = (fake: Fake, more: object = {}) => {
    fake.notices.status = {
      on: true,
      permission: 'granted',
      restricted: false,
      exempt: false,
      ...more,
    };
    fake.notices.changed();
  };
  const allow = () => screen.queryByRole('button', { name: 'Let Lemnos run in the background' });

  it('says a phone may pause Lemnos, and asks Android only on a tap', async () => {
    const { fake } = open({ device: PHONE });
    await settings();
    expect(screen.queryByText(paused)).toBeNull();
    asleep(fake);
    await screen.findByText(paused);
    expect(fake.notices.asked).toBe(0);
    expect(screen.queryByText(/paused Lemnos for/)).toBeNull();
    await fireEvent.click(allow()!);
    expect(fake.notices.asked).toBe(1);
    // Allowed in Android's question: read again, and said.
    await screen.findByText(/lets Lemnos run in the background/);
    expect(screen.getByText(/Some phones still pause apps/)).toBeTruthy();
    expect(screen.queryByText(paused)).toBeNull();
    expect(allow()).toBeNull();
  });

  it('says for how long the phone paused Lemnos, and when', async () => {
    const { fake } = open({ device: PHONE });
    await settings();
    const at = new Date(2026, 11, 31, 14, 58).getTime();
    asleep(fake, { pausedSeconds: 740, pausedAt: at });
    await screen.findByText('This phone paused Lemnos for 12 minutes, last at 14:58.');
    asleep(fake, { exempt: true, pausedSeconds: 40, pausedAt: at });
    await screen.findByText('This phone paused Lemnos for 1 minute, last at 14:58.');
    asleep(fake, { on: false, pausedSeconds: 740, pausedAt: at });
    await vi.waitFor(() => expect(screen.queryByText(/paused Lemnos for/)).toBeNull());
  });

  it('says nothing of pauses on a Mac', async () => {
    const { fake } = open(MAC);
    await settings();
    asleep(fake, { exempt: true });
    await vi.waitFor(() =>
      expect(screen.getByRole('switch', { name: /on this Mac/ }).getAttribute('aria-checked')).toBe(
        'true',
      ),
    );
    expect(screen.queryByText(/run in the background|pause/)).toBeNull();
  });

  it('keeps this phone’s own switch while the Mac is away', async () => {
    const { fake } = open({ device: PHONE });
    await settings();
    fake.state.silent = true;
    fake.tell();
    await vi.waitFor(() =>
      expect(screen.getByRole('switch', { name: 'When a task is done' }).matches(':disabled')).toBe(
        true,
      ),
    );
    expect(device(/^Notifications on this phone/).matches(':disabled')).toBe(false);
  });

  it('is only a sentence in a browser', async () => {
    open();
    await settings();
    expect(screen.getByText(/for the Mac and phone apps/)).toBeTruthy();
    expect(rows()).toEqual([]);
  });
});
