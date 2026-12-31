// What still matters of the old shell's tests: lost answers, a Mac that is away, saved copies
// that are no longer so, removal, and a reload while a run is under way.
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createClient } from '../../lib/client/client';
import { fakeTransport, type Options } from '../fake/transport';
import Root from '../Root.svelte';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});

const PHONE = { platform: 'android', role: 'companion', engineName: 'Sam’s MacBook' } as const;
const WEB = { platform: 'web', role: 'companion', engineName: 'Sam’s MacBook' } as const;

function open(options: Options = {}, fake = fakeTransport({ mode: 'quiet', ...options })) {
  const view = render(Root, { client: createClient(fake.transport) });
  return { fake, view };
}
const ready = () => screen.findAllByText('Invoice totals are off');
const row = (title: string) =>
  [...document.querySelectorAll<HTMLElement>('[data-chat]')].find((r) =>
    r.textContent?.includes(title),
  )!;
const away = (fake: ReturnType<typeof fakeTransport>) => {
  fake.state.silent = true;
  fake.tell();
  return screen.findByText('Your Mac is not answering.');
};
const draftBox = () => screen.getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement;

describe('a lost answer', () => {
  it('is said while it is checked, keeps what was typed and reads again', async () => {
    const user = userEvent.setup();
    const { fake } = open();
    await ready();
    await fireEvent.click(row('Notes from the talk'));
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'Once more');
    fake.state.lose = 'module_act';
    await user.keyboard('{Enter}');
    fake.checking();
    expect(await screen.findByText('The connection dropped. Checking with your Mac.')).toBeTruthy();
    fake.answerLost();
    expect(await screen.findByText(/did not confirm this/)).toBeTruthy();
    expect(draftBox().value).toBe('Once more');
    const after = fake.calls.filter((c) => c[0] === 'module_query').length;
    expect(after).toBeGreaterThan(0);
  });
  it('says that nothing was changed when it never reached the Mac', async () => {
    const { fake } = open({ device: PHONE, mode: 'home' });
    await ready();
    fake.state.unsent = true;
    await fireEvent.contextMenu(row('Why is the disk full?'));
    await fireEvent.click(
      within(await screen.findByRole('dialog')).getByRole('button', { name: /Stop/ }),
    );
    const sure = await screen.findByRole('dialog', { name: 'Stop this chat?' });
    await fireEvent.click(within(sure).getByRole('button', { name: 'Stop' }));
    expect(
      await screen.findByText('Your Mac did not answer, so nothing was changed.'),
    ).toBeTruthy();
  });
});

describe('a Mac that is away', () => {
  it('still changes this device’s look, and nothing else', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    await away(fake);
    const places = screen.getByRole('navigation', { name: 'Places' });
    await fireEvent.click(within(places).getByRole('button', { name: /Settings/ }));
    await fireEvent.click(await screen.findByRole('button', { name: /Appearance/ }));
    await fireEvent.click(screen.getByRole('radio', { name: 'Light' }));
    await vi.waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'));
    await fireEvent.click(screen.getByRole('switch', { name: /Reduce motion/ }));
    await vi.waitFor(() => expect(document.documentElement.dataset.motion).toBe('reduce'));
    await fireEvent.click(screen.getByRole('button', { name: 'Back to Settings' }));
    await fireEvent.click(await screen.findByRole('button', { name: /^General/ }));
    expect(
      screen.getByRole('switch', { name: /Ask before stopping/ }).closest('fieldset:disabled'),
    ).toBeTruthy();
    expect(document.documentElement.dataset.theme).toBe('light');
  });
  it('never shows a run as going on: it says what was so, and its time stands still', async () => {
    const { fake } = open({ device: PHONE, mode: 'home' });
    await ready();
    expect(row('Why is the disk full?').textContent).toMatch(/Measuring/);
    await away(fake);
    await vi.waitFor(() => expect(row('Why is the disk full?').textContent).toMatch(/Was working/));
    expect(row('Why is the disk full?').textContent).not.toMatch(/Measuring/);
    await fireEvent.click(row('Why is the disk full?'));
    expect(await screen.findByText(/Mac is away, read only/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Stop' })).toBeNull();
    expect(document.querySelector('.liveb')).toBeNull();
  });
});

describe('a saved copy', () => {
  const start = async () => {
    const first = open({ device: PHONE });
    await ready();
    first.view.unmount();
    return first.fake;
  };
  // At a cold start no copy is current: nothing has been heard from the Mac yet.
  it('that cannot be vouched for is shown at once, with its time, while the Mac is asked', async () => {
    const fake = await start();
    fake.state.stale = true;
    fake.state.holding = true;
    open({}, fake);
    await ready();
    expect(screen.getByText('Checking with your Mac.')).toBeTruthy();
    expect(screen.getByText(/Saved \d\d:\d\d\./)).toBeTruthy();
    fake.release();
    await vi.waitFor(() => expect(screen.queryByText('Checking with your Mac.')).toBeNull());
  });
  it('that is current is shown while the Mac is asked, and says it is checking', async () => {
    const fake = await start();
    fake.state.holding = true;
    open({}, fake);
    await ready();
    expect(screen.getByText('Checking with your Mac.')).toBeTruthy();
    fake.release();
    await vi.waitFor(() => expect(screen.queryByText('Checking with your Mac.')).toBeNull());
  });
  it('known to be old is still shown once the Mac is away, with its age', async () => {
    const fake = await start();
    fake.state.stale = true;
    fake.state.silent = true;
    open({}, fake);
    await ready();
    expect(await screen.findByText('Your Mac is not answering.')).toBeTruthy();
    expect(screen.getByText(/Saved \d\d:\d\d\./)).toBeTruthy();
  });
});

describe('removal', () => {
  it('is found out by the next answer, and leaves nothing of that Mac', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    fake.state.removing = true;
    fake.tell();
    expect(await screen.findByText(/This device was removed/)).toBeTruthy();
    expect(screen.queryByText('Invoice totals are off')).toBeNull();
  });
  /** What a phone keeps of words typed and of a send not yet confirmed. */
  const kept = () => {
    const entry = { request: 'a1', name: 'send', input: { chat: 'notes', text: 'kept' }, at: 0 };
    localStorage.setItem('lemnos.outbox', JSON.stringify([entry]));
    localStorage.setItem('lemnos-drafts', '{"notes":"half"}');
  };
  it('keeps drafts and unconfirmed sends where the phone only changes what it is', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    kept();
    Object.assign(fake.device, { role: 'none', canPair: true });
    fake.tell();
    await screen.findByRole('button', { name: 'Scan the code' });
    expect(localStorage.getItem('lemnos.outbox')).toContain('kept');
    expect(localStorage.getItem('lemnos-drafts')).toContain('half');
  });
  it('forgets drafts and unconfirmed sends of a removed phone', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    kept();
    fake.state.removing = true;
    fake.tell();
    await screen.findByText(/This device was removed/);
    expect(localStorage.getItem('lemnos.outbox')).toBeNull();
    expect(localStorage.getItem('lemnos-drafts')).toBeNull();
  });
  it('says that what was not yet sent is gone with the removal', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    kept();
    fake.state.removing = true;
    fake.tell();
    expect(await screen.findByText(/not yet sent was erased/)).toBeTruthy();
  });
  it('takes a browser back to the code', async () => {
    const { fake } = open({ device: WEB });
    await ready();
    fake.state.removing = true;
    fake.tell();
    expect(await screen.findByLabelText('Code')).toBeTruthy();
    expect(screen.queryByText('Invoice totals are off')).toBeNull();
  });
});

describe('a reload while a run is under way', () => {
  it('shows the run live again, read whole', async () => {
    const first = open({ mode: 'home' });
    await ready();
    first.view.unmount();
    first.fake.calls.length = 0;
    open({}, first.fake);
    await ready();
    await fireEvent.click(row('A page for my reading list'));
    first.fake.chats.tick(2);
    await vi.waitFor(() =>
      expect(document.querySelector('.live li.cur')?.textContent).toMatch(/index\.html/),
    );
    const asked = first.fake.calls
      .filter((c) => c[0] === 'module_query')
      .map((c) => c[1] as { name: string; input: { after?: number } })
      .filter((p) => p.name === 'chat');
    expect(asked[0]!.input.after).toBeUndefined();
  });
});

describe('a phone whose Mac is away', () => {
  const places = () => screen.getByRole('navigation', { name: 'Places' });
  const go = (name: RegExp) => fireEvent.click(within(places()).getByRole('button', { name }));

  it.each([
    [/Activity/, 'activity'],
    [/Analysis/, 'analysis'],
  ])('says so on %s, and that nothing of it is saved yet', async (name) => {
    const { fake } = open({ device: PHONE });
    await ready();
    await away(fake);
    await go(name);
    expect(await screen.findByText('Not saved on this phone yet.')).toBeTruthy();
    expect(screen.getByText('Your Mac is not answering.')).toBeTruthy();
  });
  it('shows the Activity it saved, under the away notice', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    await go(/Activity/);
    await screen.findByText('Fix it with a helper');
    await go(/Home/);
    await away(fake);
    await go(/Activity/);
    expect(await screen.findByText('Fix it with a helper')).toBeTruthy();
    expect(screen.getByText(/Saved \d\d:\d\d\./)).toBeTruthy();
  });
  it('says a chat it never saved is not saved, never a blank page', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    await away(fake);
    await fireEvent.click(row('Notes from the talk'));
    expect(await screen.findByText('Not saved on this phone yet.')).toBeTruthy();
  });
  it('dates what it shows by the newest of it, not by an older copy', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    fake.state.old = 3_600_000;
    await away(fake);
    await fireEvent.click(row('Notes from the talk'));
    const hour = (t: number) =>
      new Date(t).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
    await new Promise((r) => setTimeout(r, 30));
    expect(document.body.textContent).not.toContain(`Saved ${hour(Date.now() - 3_600_000)}`);
  });
  it('never lets a step’s seconds jump back', async () => {
    const { fake } = open({ device: PHONE, mode: 'home' });
    await ready();
    await fireEvent.click(row('A page for my reading list'));
    await vi.waitFor(() => expect(document.querySelector('.liveb')).toBeTruthy());
    const running = screen.getByRole('textbox', { name: 'Message' });
    expect(running).toBeTruthy();
    fake.state.old = 3_600_000;
    await away(fake);
    expect(document.querySelector('.liveb')).toBeNull();
    expect(document.querySelector('.turns')!.textContent).not.toMatch(/\b0 s\b/);
  });
  it('keeps to the state in words on Home, not the latest words', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    expect(row('Notes from the talk').textContent).toContain('Done');
    expect(row('Notes from the talk').textContent).not.toContain('six points');
    await away(fake);
  });
  it('dates what it shows by when the Mac was last heard from, not by the last read', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    // Nothing changed for a while, so nothing was read, but the open stream kept saying so.
    const heard = Date.now() + 3 * 60_000;
    fake.device.heardAt = heard;
    await away(fake);
    const at = new Date(heard).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
    await vi.waitFor(() => expect(document.body.textContent).toContain(`Saved ${at}.`));
  });
  it('hears at once that the phone has no network', async () => {
    const { fake } = open({ device: PHONE });
    await ready();
    fake.state.silent = true;
    window.dispatchEvent(new Event('offline'));
    expect(await screen.findByText('Your Mac is not answering.')).toBeTruthy();
  });
});

describe('a send whose answer is lost', () => {
  const acts = (fake: ReturnType<typeof fakeTransport>) =>
    fake.calls
      .filter((c) => c[0] === 'module_act')
      .map((c) => c[1] as { name: string; request?: string; input: { text?: string } });
  const box = () => screen.getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement;

  async function sendAndLose() {
    const user = userEvent.setup();
    const { fake, view } = open({ device: PHONE });
    await ready();
    await fireEvent.click(row('Notes from the talk'));
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'Only once');
    fake.state.swallow = true;
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByText('Not confirmed yet')).toBeTruthy();
    return { fake, view };
  }

  it('shows it as yours, not in the box, and asks again under the same number', async () => {
    const { fake } = await sendAndLose();
    expect(box().value).toBe('');
    expect(screen.getAllByText('Only once').length).toBeGreaterThan(0);
    fake.state.swallow = false;
    fake.tell();
    await vi.waitFor(() => expect(screen.queryByText('Not confirmed yet')).toBeNull());
    const sends = acts(fake).filter((a) => a.name === 'send');
    expect(sends.length).toBeGreaterThan(1);
    expect(new Set(sends.map((a) => a.request)).size).toBe(1);
    const view = await fake.chats.query('chat', { id: 'notes' });
    expect(view.messages.filter((m) => m.text === 'Only once')).toHaveLength(1);
  });
  it('shows the same message sent again as one of its own, waiting', async () => {
    const { fake } = await sendAndLose();
    const user = userEvent.setup();
    await new Promise((r) => setTimeout(r, 1100));
    await user.type(box(), 'Only once');
    await fireEvent.click(screen.getByRole('button', { name: /Send/ }));
    expect(await screen.findByText('Waiting for the one before')).toBeTruthy();
    fake.state.swallow = false;
    fake.tell();
    await vi.waitFor(() => expect(localStorage.getItem('lemnos.outbox')).toBeNull());
    const chat = await fake.chats.query('chat', { id: 'notes' });
    expect(chat.messages.filter((m) => m.text === 'Only once')).toHaveLength(2);
  });
  it('is kept over a restart of the app, and then simply sent', async () => {
    const { fake, view } = await sendAndLose();
    view.unmount();
    fake.state.swallow = false;
    open({}, fake);
    await ready();
    await vi.waitFor(() => expect(localStorage.getItem('lemnos.outbox')).toBeNull());
    const sends = acts(fake).filter((a) => a.name === 'send');
    expect(new Set(sends.map((a) => a.request)).size).toBe(1);
    const chat = await fake.chats.query('chat', { id: 'notes' });
    expect(chat.messages.filter((m) => m.text === 'Only once')).toHaveLength(1);
  });
  it('begins one chat, not two, for a first message', async () => {
    const user = userEvent.setup();
    const { fake } = open({ device: PHONE });
    await ready();
    await fireEvent.click(screen.getByRole('button', { name: /Find or ask anything/ }));
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'A first message');
    fake.state.swallow = true;
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findAllByText('Not confirmed yet')).not.toHaveLength(0);
    fake.state.swallow = false;
    fake.tell();
    await vi.waitFor(() => expect(screen.queryByText('Not confirmed yet')).toBeNull());
    const chats = await fake.chats.query('list', {});
    expect(chats.filter((c) => c.title === 'A first message')).toHaveLength(1);
  });
  it.each(['silent', 'hang'] as const)(
    'keeps a first message on screen when its chat cannot be read yet (%s)',
    async (after) => {
      const user = userEvent.setup();
      const { fake } = open({ device: PHONE });
      await ready();
      await fireEvent.click(screen.getByRole('button', { name: /Find or ask anything/ }));
      await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'A first message');
      fake.state.after = after;
      await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
      await vi.waitFor(() =>
        expect(document.querySelector('.pending .you')?.textContent).toBe('A first message'),
      );
      expect(await screen.findByText('Sent')).toBeTruthy();
      expect(document.querySelector('.pending .you')?.textContent).toBe('A first message');
      expect(screen.queryByText('Not saved on this phone yet.')).toBeNull();
      if (after === 'hang') return;
      fake.state.after = '';
      fake.state.silent = false;
      fake.tell();
      // The chat's own message takes its place, once.
      await vi.waitFor(() => expect(document.querySelector('.pending')).toBeNull());
      expect(document.querySelector('.turns')!.textContent).toContain('A first message');
    },
  );
  it('keeps a message in an existing chat on screen when the chat cannot be read yet', async () => {
    const user = userEvent.setup();
    const { fake } = open({ device: PHONE });
    await ready();
    await fireEvent.click(row('Notes from the talk'));
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'Just before');
    fake.state.after = 'silent';
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByText(/Mac is away, read only/)).toBeTruthy();
    await vi.waitFor(() =>
      expect(document.querySelector('.pending .you')?.textContent).toBe('Just before'),
    );
  });
  it.each(['silent', 'hang'] as const)('says that Carry on was sent (%s)', async (after) => {
    const { fake } = open({ device: PHONE, mode: 'states' });
    await ready();
    await fireEvent.click(row('Write the weekly summary'));
    const button = await screen.findByRole('button', { name: 'Carry on' });
    fake.state.after = after;
    await fireEvent.click(button);
    expect(await screen.findByText('Carry on: Sent')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Carry on' })).toBeNull();
  });
  it('says that words put back were not sent, and why, until something is typed', async () => {
    const user = userEvent.setup();
    const { fake } = open({ device: PHONE });
    await ready();
    await fireEvent.click(row('Notes from the talk'));
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'Kept here');
    fake.state.unsent = true;
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await vi.waitFor(() => expect(box().value).toBe('Kept here'));
    const line = () => document.querySelector('.unsent')?.textContent;
    expect(line()).toBe('Not sent. Your Mac did not answer, so nothing was changed.');
    // Longer than a passing notice lasts.
    await new Promise((r) => setTimeout(r, 2700));
    expect(line()).toBeTruthy();
    fake.state.unsent = false;
    fake.tell();
    await vi.waitFor(() => expect(box().disabled).toBe(false));
    await user.type(box(), '!');
    expect(line()).toBeUndefined();
  }, 10_000);
  it('says at once that the Mac cannot be reached when there is no network', async () => {
    const user = userEvent.setup();
    const { fake } = open({ device: PHONE });
    await ready();
    await fireEvent.click(row('Notes from the talk'));
    await user.type(await screen.findByRole('textbox', { name: 'Message' }), 'Kept here');
    Object.defineProperty(navigator, 'onLine', { value: false, configurable: true });
    await fireEvent.keyDown(box(), { key: 'Enter' });
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByText('Not sent. Your Mac cannot be reached.')).toBeTruthy();
    expect(box().value).toBe('Kept here');
    expect(acts(fake).filter((a) => a.name === 'send')).toEqual([]);
    Object.defineProperty(navigator, 'onLine', { value: true, configurable: true });
  });
});
