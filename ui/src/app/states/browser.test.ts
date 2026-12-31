// A browser on the tailnet: nothing of a chat is saved in it, the keys it keeps for itself are
// not promised, and a narrow window gets the phone's layout.
import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createClient } from '../../lib/client/client';
import { fakeTransport } from '../fake/transport';
import Root from '../Root.svelte';

let narrow = false;
const heard = new Set<() => void>();
beforeAll(() => {
  window.matchMedia = ((query: string) => ({
    get matches() {
      return narrow && query.includes('max-width');
    },
    addEventListener: (_: string, f: () => void) => query.includes('max-width') && heard.add(f),
    removeEventListener: (_: string, f: () => void) => heard.delete(f),
  })) as never;
});

const widen = (to: boolean) => {
  narrow = !to;
  for (const f of heard) f();
};

const open = () => {
  const fake = fakeTransport({
    mode: 'quiet',
    device: { platform: 'web', role: 'companion', engineName: 'Sam’s MacBook' },
  });
  render(Root, { client: createClient(fake.transport) });
  return fake;
};
const row = () => document.querySelector<HTMLElement>('[data-chat="notes"]')!;
const stored = () =>
  Object.keys(localStorage)
    .map((k) => localStorage.getItem(k))
    .join(' ');

describe('a browser', () => {
  beforeEach(() => {
    narrow = false;
  });
  it('saves nothing of a chat, and still keeps a draft while it is open', async () => {
    const user = userEvent.setup();
    open();
    await screen.findByText('Notes from the talk');
    await fireEvent.click(row());
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'half a secret');
    await fireEvent.click(screen.getByRole('button', { name: /Invoice totals are off/ }));
    await fireEvent.click(screen.getByRole('button', { name: /Notes from the talk/ }));
    expect((screen.getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement).value).toBe(
      'half a secret',
    );
    expect(stored()).not.toMatch(/half a secret|Notes from the talk/);
  });
  it('keeps an unconfirmed send over a reload of the tab, under the same number', async () => {
    const user = userEvent.setup();
    const fake = open();
    await screen.findByText('Notes from the talk');
    await fireEvent.click(row());
    await user.type(
      await screen.findByRole('textbox', { name: 'Message' }),
      'Once from the browser',
    );
    fake.state.swallow = true;
    await fireEvent.click(screen.getByRole('button', { name: /^Send/ }));
    await screen.findByText('Not confirmed yet');
    expect(stored()).not.toContain('Once from the browser');
    cleanup();
    fake.state.swallow = false;
    render(Root, { client: createClient(fake.transport) });
    await vi.waitFor(() => expect(sessionStorage.getItem('lemnos.outbox')).toBeNull());
    const numbers = fake.calls
      .filter((c) => c[0] === 'module_act')
      .map((c) => c[1] as { name: string; request?: string })
      .filter((c) => c.name === 'send')
      .map((c) => c.request);
    expect(numbers.length).toBeGreaterThan(1);
    expect(new Set(numbers).size).toBe(1);
    const chat = await fake.chats.query('chat', { id: 'notes' });
    expect(chat.messages.filter((m) => m.text === 'Once from the browser')).toHaveLength(1);
  });
  it('offers Option for the places, since it keeps Command and a number', async () => {
    open();
    await screen.findByText('Notes from the talk');
    await fireEvent.keyDown(document.body, { key: 'k', metaKey: true });
    const list = screen.getByRole('listbox');
    expect(within(list).getByRole('option', { name: /Activity.*⌥3/ })).toBeTruthy();
    await fireEvent.keyDown(document.body, { key: 'Escape' });
    await fireEvent.keyDown(document.body, { key: '£', code: 'Digit3', altKey: true });
    expect(await screen.findByRole('heading', { name: 'Activity' })).toBeTruthy();
  });
  it('changes to the phone’s layout when the window narrows, keeping what was typed', async () => {
    const user = userEvent.setup();
    open();
    await screen.findByText('Notes from the talk');
    expect(document.querySelector('.lm.mac')).toBeTruthy();
    await fireEvent.click(row());
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'still here');
    widen(false);
    await vi.waitFor(() => expect(document.querySelector('.lm.phone')).toBeTruthy());
    // The same chat stays open.
    expect(
      ((await screen.findByRole('textbox', { name: 'Message' })) as HTMLTextAreaElement).value,
    ).toBe('still here');
  });
  it('has a key of its own for search, and does not advertise the browser’s', async () => {
    open();
    await screen.findByText('Notes from the talk');
    await fireEvent.keyDown(document.body, { key: '÷', code: 'Slash', altKey: true });
    expect(await screen.findByRole('listbox')).toBeTruthy();
    await fireEvent.keyDown(document.body, { key: 'Escape' });
    const places = screen.getByRole('navigation', { name: 'Places' });
    await fireEvent.click(within(places).getByRole('button', { name: /Settings/ }));
    await fireEvent.click(await screen.findByRole('button', { name: /^Shortcuts/ }));
    const keys = [...document.querySelectorAll('.se kbd')].map((k) => k.textContent).join(' ');
    expect(keys).toContain('⌥ /');
    expect(keys).not.toContain('⌘');
  });
  it('does not offer what only the Mac has', async () => {
    open();
    await screen.findByText('Notes from the talk');
    const places = screen.getByRole('navigation', { name: 'Places' });
    await fireEvent.click(within(places).getByRole('button', { name: /Settings/ }));
    await screen.findByRole('switch', { name: /Ask before stopping/ });
    expect(screen.queryByRole('switch', { name: /Open at login/ })).toBeNull();
  });
  it('keeps what is typed anywhere while the window is resized and back', async () => {
    const user = userEvent.setup();
    open();
    await screen.findByText('Notes from the talk');
    // Home's line becomes the phone's new chat page.
    await user.type(document.querySelector<HTMLInputElement>('[data-find]')!, 'asked at home');
    widen(false);
    const box = () => screen.getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement;
    await vi.waitFor(() => expect(box().value).toBe('asked at home'));
    widen(true);
    await vi.waitFor(() =>
      expect(document.querySelector<HTMLInputElement>('[data-find]')?.value).toBe('asked at home'),
    );
    // A question being answered stays, with what was typed in it.
    await fireEvent.click(
      within(screen.getByRole('navigation', { name: 'Places' })).getByRole('button', {
        name: /Chat/,
      }),
    );
    await fireEvent.contextMenu(row());
    await fireEvent.click(screen.getByRole('menuitem', { name: /Rename/ }));
    const name = () => screen.getByRole('textbox', { name: 'Rename chat' }) as HTMLInputElement;
    await user.clear(name());
    await user.type(name(), 'half a name');
    widen(false);
    await vi.waitFor(() => expect(document.querySelector('.lm.phone')).toBeTruthy());
    expect(name().value).toBe('half a name');
    widen(true);
    // And what is typed in Settings.
    await vi.waitFor(() => expect(document.querySelector('.lm.mac')).toBeTruthy());
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    const places = screen.getByRole('navigation', { name: 'Places' });
    await fireEvent.click(within(places).getByRole('button', { name: /Settings/ }));
    await user.type(await screen.findByRole('searchbox', { name: 'Find a setting' }), 'theme');
    widen(false);
    await vi.waitFor(() => expect(document.querySelector('.lm.phone')).toBeTruthy());
    expect(
      ((await screen.findByRole('searchbox', { name: 'Find a setting' })) as HTMLInputElement)
        .value,
    ).toBe('theme');
    widen(true);
  });
  it('saves nothing but its own look and that it is paired', async () => {
    const user = userEvent.setup();
    open();
    await screen.findByText('Notes from the talk');
    await fireEvent.click(row());
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'go');
    await fireEvent.click(screen.getByRole('button', { name: /^Send/ }));
    await fireEvent.keyDown(screen.getByRole('separator'), { key: 'ArrowRight' });
    expect(Object.keys(localStorage).filter((k) => !/theme|textSize|[mM]otion/.test(k))).toEqual(
      [],
    );
  });
  it('forgets what was typed when it is removed', async () => {
    const user = userEvent.setup();
    const fake = open();
    await screen.findByText('Notes from the talk');
    await fireEvent.click(row());
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'not for later');
    fake.state.removing = true;
    fake.tell();
    await screen.findByText(/This device was removed/);
    fake.state.removing = false;
    await user.type(screen.getByLabelText('Code'), '12345678');
    await fireEvent.click(screen.getByRole('button', { name: 'Connect' }));
    await screen.findByText('Notes from the talk');
    await fireEvent.click(row());
    expect(
      ((await screen.findByRole('textbox', { name: 'Message' })) as HTMLTextAreaElement).value,
    ).toBe('');
  });
});
