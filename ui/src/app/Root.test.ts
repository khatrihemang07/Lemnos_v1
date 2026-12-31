import { fireEvent, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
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
const WEB = { platform: 'web', role: 'companion', engineName: 'Sam’s MacBook' } as const;

function open(options: Options = {}) {
  const fake = fakeTransport({ mode: 'quiet', ...options });
  const view = render(Root, { client: createClient(fake.transport) });
  return { fake, view };
}
const ready = () => screen.findAllByText('Invoice totals are off');
const places = () =>
  within(screen.getByRole('navigation', { name: 'Places' }))
    .getAllByRole('button')
    .map((b) => b.textContent?.replace(/\d/g, '').trim() || b.getAttribute('aria-label'));
const go = (name: string) =>
  fireEvent.click(
    within(screen.getByRole('navigation', { name: 'Places' })).getByRole('button', {
      name: new RegExp(name),
    }),
  );
const heading = () => document.querySelector('h1')?.textContent;
const methods = (fake: ReturnType<typeof fakeTransport>, method: string) =>
  fake.calls.filter((c) => c[0] === method).map((c) => c[1]);

describe('the five places', () => {
  it('are all in the dock, mounted on the engine, and reached with Cmd and a number', async () => {
    const { fake } = open();
    await ready();
    expect(places()).toEqual(['Home', 'Chat', 'Activity', 'Analysis', 'Settings']);
    await go('Activity');
    await vi.waitFor(() =>
      expect(methods(fake, 'module_query')).toContainEqual(
        expect.objectContaining({ module: 'chat', name: 'activity' }),
      ),
    );
    await go('Analysis');
    await vi.waitFor(() =>
      expect(methods(fake, 'module_query')).toContainEqual(
        expect.objectContaining({ name: 'analysis' }),
      ),
    );
    await fireEvent.keyDown(document.body, { key: '5', code: 'Digit5', metaKey: true });
    expect(await screen.findByRole('searchbox', { name: 'Find a setting' })).toBeTruthy();
  });
  it('tells the app the first frame is drawn', async () => {
    const { fake } = open();
    await ready();
    await vi.waitFor(() => expect(methods(fake, 'shown')).toHaveLength(1));
  });
});

describe('settings take effect', () => {
  it('rail, theme, text size and reduced motion', async () => {
    open({
      settings: { navigation: 'rail', theme: 'light', textSize: 'large', reduceMotion: true },
    });
    await ready();
    expect(document.querySelector('.lm')!.classList.contains('rail')).toBe(true);
    const root = document.documentElement.dataset;
    expect([root.theme, root.textSize, root.motion]).toEqual(['light', 'large', 'reduce']);
  });
  it('opens on the last chat', async () => {
    open({ settings: { openFirst: 'lastChat' } });
    expect(await screen.findByRole('textbox', { name: 'Message' })).toBeTruthy();
  });
  it('asks before stopping, when told to', async () => {
    const { fake } = open({ mode: 'home', settings: { askBeforeStop: true } });
    await ready();
    await fireEvent.contextMenu(screen.getAllByText('A page for my reading list')[0]!);
    await fireEvent.click(await screen.findByRole('menuitem', { name: /Stop/ }));
    expect(methods(fake, 'module_act')).toEqual([]);
    await fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Stop this chat?' })).getByRole('button', {
        name: 'Stop',
      }),
    );
    await vi.waitFor(() =>
      expect(methods(fake, 'module_act')).toContainEqual(expect.objectContaining({ name: 'stop' })),
    );
  });
  it('stops asking about a chat whose work has ended meanwhile', async () => {
    const { fake } = open({ mode: 'home', settings: { askBeforeStop: true } });
    await ready();
    await fireEvent.contextMenu(screen.getAllByText('A page for my reading list')[0]!);
    await fireEvent.click(await screen.findByRole('menuitem', { name: /Stop/ }));
    screen.getByRole('dialog', { name: 'Stop this chat?' });
    const rows = await fake.chats.query('list', {});
    const chat = rows.find((r) => r.title === 'A page for my reading list')!.id;
    await fake.chats.act('stop', { chat });
    await vi.waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });
  it('saves the theme through the engine', async () => {
    const { fake } = open();
    await ready();
    await fireEvent.keyDown(document.body, { key: '∂', code: 'KeyD', altKey: true });
    await vi.waitFor(() =>
      expect(methods(fake, 'settings_set')).toEqual([{ patch: { theme: 'light' } }]),
    );
  });
});

describe('connecting', () => {
  it('gives a phone the steps and no bottom bar, then connects by scanning', async () => {
    open({ device: { platform: 'android', role: 'none', canPair: true } });
    expect(await screen.findByRole('heading', { name: 'Connect to your Mac' })).toBeTruthy();
    expect(screen.queryByRole('navigation')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Scan the code' }));
    await ready();
    expect(places()).toHaveLength(5);
  });
  it('takes a typed address and code, and says beside them what is wrong', async () => {
    const user = userEvent.setup();
    open({ device: { platform: 'android', role: 'none', canPair: true } });
    await user.click(await screen.findByRole('button', { name: 'Type it instead' }));
    await user.click(screen.getByRole('button', { name: 'Connect' }));
    expect(screen.getByRole('alert').textContent).toBe('Enter the address shown on your Mac.');
    await user.type(screen.getByLabelText('Address'), 'sams-macbook.local');
    await user.type(screen.getByLabelText('Code'), '123');
    await user.click(screen.getByRole('button', { name: 'Connect' }));
    expect(screen.getByRole('alert').textContent).toBe('The code has 8 digits.');
    await user.clear(screen.getByLabelText('Code'));
    await user.type(screen.getByLabelText('Code'), '00000000{Enter}');
    expect((await screen.findByRole('alert')).textContent).toBe('That code is not right.');
  });
  it('asks a browser for the code only', async () => {
    open({ device: { platform: 'web', role: 'none', canPair: true } });
    await screen.findByLabelText('Code');
    expect(screen.queryByLabelText('Address')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Scan the code' })).toBeNull();
  });
  it('says it was removed, also when removed while open', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    localStorage.setItem('lemnos-drafts', '{"invoice":"half a thought"}');
    Object.assign(fake.device, { role: 'none', removed: true, canPair: true });
    fake.tell();
    expect(
      await screen.findByText(
        /This device was removed from Sam’s MacBook\. Its saved copy has been erased\./,
      ),
    ).toBeTruthy();
    // What was typed for that Mac's chats goes with the saved copy.
    expect(localStorage.getItem('lemnos-drafts')).toBeNull();
  });
  it('offers a phone with samples a Mac, and can keep them', async () => {
    open({ device: { platform: 'android', role: 'samples', canPair: true } });
    await ready();
    await go('Settings');
    await fireEvent.click(await screen.findByRole('button', { name: /Devices/ }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Connect' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Keep using samples' }));
    expect(await screen.findByRole('navigation', { name: 'Places' })).toBeTruthy();
  });
  it('says when a device has no engine and cannot pair', async () => {
    open({ device: { platform: 'android', role: 'none', canPair: false } });
    expect(await screen.findByRole('heading', { name: 'This phone has no engine' })).toBeTruthy();
  });
});

describe('a Mac that stops answering', () => {
  it('says so, turns changes off, and comes back with Try again', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    fake.state.silent = true;
    fake.tell();
    expect(await screen.findByText('Your Mac is not answering.')).toBeTruthy();
    expect(heading()).toBe('Your Mac is away.');
    expect((await ready()).length).toBeGreaterThan(0);
    fake.state.silent = false;
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await vi.waitFor(() => expect(screen.queryByText('Your Mac is not answering.')).toBeNull());
  });
  it('shows the saved copy on a cold start', async () => {
    const first = open({ device: PHONE });
    await ready();
    first.view.unmount();
    first.fake.state.silent = true;
    render(Root, { client: createClient(first.fake.transport) });
    await ready();
    expect(await screen.findByText('Your Mac is not answering.')).toBeTruthy();
    expect(screen.getByText(/Saved \d\d:\d\d\./)).toBeTruthy();
  });
  it('has nothing to show a browser, and speaks of the Mac and Tailscale', async () => {
    const fake = fakeTransport({ device: WEB });
    fake.state.silent = true;
    render(Root, { client: createClient(fake.transport) });
    expect(await screen.findByRole('heading', { name: 'Your Mac is not answering' })).toBeTruthy();
    expect(screen.getByText(/Tailscale/)).toBeTruthy();
    fake.state.silent = false;
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await ready();
  });
});

describe('another version on the Mac', () => {
  it('shows only the update message when the core differs', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    fake.state.contract = 'other';
    fake.tell();
    expect(await screen.findByRole('heading', { name: /it with your Mac\.$/ })).toBeTruthy();
    expect(screen.queryByRole('navigation')).toBeNull();
  });
  it('does not ask a chat module it does not understand', async () => {
    const fake = fakeTransport({ device: PHONE });
    fake.state.chatContract = 'other';
    render(Root, { client: createClient(fake.transport) });
    await screen.findByRole('navigation', { name: 'Places' });
    expect(methods(fake, 'module_query')).toEqual([]);
  });
});

describe('back', () => {
  it('closes what is on top, then goes Home, then lets the app be left', async () => {
    open({ device: PHONE });
    await ready();
    const back = () => window.lemnos!.handleBack();
    expect(back()).toBe(false);
    await fireEvent.click(screen.getByRole('button', { name: /Notes from the talk/ }));
    await fireEvent.click(await screen.findByRole('button', { name: 'More actions' }));
    expect(back()).toBe(true);
    await vi.waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(back()).toBe(true);
    await vi.waitFor(() => expect(screen.queryByRole('textbox', { name: 'Message' })).toBeNull());
    await go('Analysis');
    expect(back()).toBe(true);
    await vi.waitFor(() => expect(heading()).toContain('need you'));
    expect(back()).toBe(false);
  });
  it('tells the host which theme is showing', async () => {
    const heard = vi.fn();
    window.addEventListener('lemnos:theme', heard);
    open({ settings: { theme: 'light' } });
    await ready();
    expect((heard.mock.lastCall![0] as CustomEvent).detail).toEqual({ theme: 'light' });
    expect(window.lemnos!.theme).toBe('light');
    window.removeEventListener('lemnos:theme', heard);
  });
});

describe('a Mac with no AI set up', () => {
  it('says so on Home, and leads to where one is added', async () => {
    const fake = fakeTransport({ mode: 'empty' });
    fake.state.noProfiles = true;
    render(Root, { client: createClient(fake.transport) });
    expect(await screen.findByText('No AI is set up yet.')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Add a profile' }));
    expect(await screen.findByRole('button', { name: 'Add your own address' })).toBeTruthy();
  });
  it('says nothing of it where there is one', async () => {
    open();
    await ready();
    expect(screen.queryByText('No AI is set up yet.')).toBeNull();
  });
});

describe('links', () => {
  it('leave the app instead of replacing it', async () => {
    const opened = vi.fn();
    window.open = opened;
    open({ mode: 'states' });
    await ready();
    await fireEvent.click(screen.getAllByText(/nightly export/)[0]!);
    await fireEvent.click(await screen.findByRole('link', { name: 'The guide' }));
    expect(opened).toHaveBeenCalledWith(
      'https://example.org/guide',
      '_blank',
      'noopener,noreferrer',
    );
  });
});
