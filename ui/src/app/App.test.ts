import { fireEvent, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App.svelte';
import { FakeClient, type Mode } from './fake/fake';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});
beforeEach(() => localStorage.clear());

async function open(mode: Mode = 'home', phone = false) {
  const client = new FakeClient(mode, phone ? 'android' : 'browser');
  render(App, { props: { client, phone } });
  if (mode !== 'error' && mode !== 'empty') await screen.findAllByText('Invoice totals are off');
  return client;
}
const press = (key: string, more: KeyboardEventInit = {}) =>
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...more });

describe('What a stopped AI left running', () => {
  for (const phone of [false, true])
    it(`is said quietly and ended with one button, ${phone ? 'on a phone' : 'on the Mac'}`, async () => {
      const client = new FakeClient('quiet', phone ? 'android' : 'browser');
      const id = (await client.act('send', {
        text: 'Wait a while',
        profile: 'command',
      })) as string;
      await client.act('stop', { chat: id });
      const act = vi.spyOn(client, 'act');
      render(App, { props: { client, phone } });
      await userEvent.click((await screen.findAllByText('Wait a while'))[0]!);
      if (!phone) await press('Enter');
      expect(await screen.findByText(/1 command is still running/)).toBeTruthy();
      await userEvent.click(screen.getByRole('button', { name: 'End it' }));
      expect(act).toHaveBeenCalledWith('close', { chat: id });
      await vi.waitFor(() => expect(screen.queryByText(/still running/)).toBeNull());
      expect(screen.getAllByRole('button', { name: 'Carry on' }).length).toBeGreaterThan(0);
    });
});

describe('Home', () => {
  it('says what is going on and shows every place but Settings without an engine', async () => {
    await open();
    expect(screen.getByRole('status', { name: '' })).toBeTruthy();
    expect(document.querySelector('h1')!.textContent).toBe('Three working. Two need you.');
    const places = within(screen.getByRole('navigation', { name: 'Places' })).getAllByRole(
      'button',
    );
    expect(places.map((b) => b.getAttribute('aria-label'))).toEqual([
      'Home',
      'Chat, 2 need you',
      'Activity',
      'Analysis',
    ]);
  });
  it('moves with the arrows, opens with Return and comes back to the same row with Escape', async () => {
    await open();
    const find = screen.getByRole('textbox', { name: 'Find or ask anything' });
    find.focus();
    await press('ArrowDown');
    await press('ArrowDown');
    const row = () => document.querySelector('.row.sel .t')?.textContent;
    expect(row()).toBe('Sort the recipe folder');
    await press('Enter');
    await vi.waitFor(() => expect(screen.getByRole('textbox', { name: 'Message' })).toBeTruthy());
    await press('Escape');
    await vi.waitFor(() => expect(row()).toBe('Sort the recipe folder'));
  });
  it('brings the selected row into view on coming back, and in the chat list', async () => {
    const seen: string[] = [];
    Element.prototype.scrollIntoView = function (this: Element) {
      seen.push(this.matches('.row.sel, .item[aria-current=true]') ? this.textContent! : '');
    };
    await open();
    screen.getByRole('textbox', { name: 'Find or ask anything' }).focus();
    await press('ArrowDown');
    await press('Enter');
    await vi.waitFor(() => expect(screen.getByRole('textbox', { name: 'Message' })).toBeTruthy());
    const title = document.querySelector('.item[aria-current=true] b')!.textContent!;
    await vi.waitFor(() => expect(seen.some((t) => t.includes(title))).toBe(true));
    seen.length = 0;
    await press('Escape');
    await vi.waitFor(() => expect(seen.some((t) => t.includes(title))).toBe(true));
    delete (Element.prototype as Partial<Element>).scrollIntoView;
  });
  it('asks with what is typed and stays on Home', async () => {
    const user = userEvent.setup();
    const client = await open('quiet');
    const act = vi.spyOn(client, 'act');
    await user.type(
      screen.getByRole('textbox', { name: 'Find or ask anything' }),
      'Tidy my desk{Enter}',
    );
    expect(act).toHaveBeenCalledWith(
      'send',
      expect.objectContaining({ text: 'Tidy my desk', profile: 'claude-work', model: 'Opus 5.6' }),
    );
    expect(await screen.findByText('Sent to Claude work')).toBeTruthy();
  });
  it('chooses a profile with @', async () => {
    const user = userEvent.setup();
    await open('quiet');
    const find = screen.getByRole('textbox', { name: 'Find or ask anything' });
    await user.type(find, 'x @');
    expect(screen.getByRole('listbox', { name: 'Choose profile and model' })).toBeTruthy();
    await user.keyboard('codex{Enter}');
    expect(document.querySelector('[data-who=home]')!.textContent).toContain('Codex');
    expect((find as HTMLInputElement).value).toBe('x ');
  });
  it('starts a new chat with Command Return though a chat is found', async () => {
    const user = userEvent.setup();
    const client = await open();
    const act = vi.spyOn(client, 'act');
    await user.type(screen.getByRole('textbox', { name: 'Find or ask anything' }), 'recipe');
    expect(document.querySelector('.row.sel .t')!.textContent).toBe('Sort the recipe folder');
    expect(document.querySelector('[data-row=ask] .e')!.textContent).toContain('⌘⏎');
    await press('Enter', { metaKey: true });
    expect(act).toHaveBeenCalledWith(
      'send',
      expect.objectContaining({ text: 'recipe', chat: undefined }),
    );
    expect(await screen.findByText(/^Sent to /)).toBeTruthy();
  });
  it('keeps Command Return for a new chat while a stuck one is found, and does nothing with no words', async () => {
    const user = userEvent.setup();
    const client = await open();
    const act = vi.spyOn(client, 'act');
    const find = screen.getByRole('textbox', { name: 'Find or ask anything' });
    find.focus();
    await press('Enter', { metaKey: true });
    expect(act).not.toHaveBeenCalled();
    const rows = await client.query('list', {});
    const stuck = rows.find((c) => c.state === 'limited' || c.state === 'waiting')!;
    await user.type(find, stuck.title);
    await press('Enter', { metaKey: true });
    expect(act).toHaveBeenCalledWith('send', expect.objectContaining({ text: stuck.title }));
    expect(act).not.toHaveBeenCalledWith('giveTo', expect.anything());
  });
  it('goes between AIs with left and right, and between their models with up and down', async () => {
    const user = userEvent.setup();
    await open('quiet');
    const who = () => document.querySelector('[data-who=home]')!.textContent;
    await user.type(screen.getByRole('textbox', { name: 'Find or ask anything' }), '@');
    expect(screen.getByRole('tab', { selected: true }).textContent).toContain('Claude');
    expect(screen.getAllByRole('option')).toHaveLength(7);
    await user.keyboard('{ArrowRight}');
    expect(screen.getAllByRole('option').map((x) => x.textContent!.trim())).toEqual([
      'Default as in the terminal',
      'GPT 6 Luna',
      'GPT 5.6 Luna',
    ]);
    expect(who()).toContain('Claude work');
    await user.keyboard('{ArrowDown}{Enter}');
    expect(who()).toMatch(/^Codex\s*GPT/);
    await user.type(screen.getByRole('textbox', { name: 'Find or ask anything' }), '@');
    await user.keyboard('personal opus{Enter}');
    expect(who()).toMatch(/^Claude personal\s*Opus 5.6/);
  });
  it('jumps with Cmd+K', async () => {
    const user = userEvent.setup();
    await open();
    await press('k', { metaKey: true });
    await user.type(screen.getByRole('textbox', { name: 'Search or jump' }), 'lisbon{Enter}');
    await vi.waitFor(() =>
      expect(document.querySelector('.chead h1')?.textContent).toBe('Rename the Lisbon photos'),
    );
  });
  it('shows an error with a way to try again, and an empty start', async () => {
    await open('error');
    const again = await screen.findByRole('button', { name: 'Try again' });
    await fireEvent.click(again);
    expect((await screen.findAllByText('Invoice totals are off')).length).toBeGreaterThan(0);
  });
  it('says when there are no chats', async () => {
    await open('empty');
    expect(await screen.findByText(/No chats yet/)).toBeTruthy();
  });
});

describe('Chat', () => {
  const into = async (title: string, mode: Mode = 'quiet') => {
    const client = await open(mode);
    await fireEvent.click(screen.getAllByText(title)[0]!);
    await screen.findByRole('textbox', { name: 'Message' });
    return client;
  };
  it('keeps a draft for each chat', async () => {
    const user = userEvent.setup();
    await into('Invoice totals are off');
    const box = () => screen.getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement;
    await user.type(box(), 'half');
    await fireEvent.click(screen.getByRole('button', { name: /Notes from the talk/ }));
    expect(box().value).toBe('');
    await fireEvent.click(screen.getByRole('button', { name: /Invoice totals are off/ }));
    expect(box().value).toBe('half');
  });
  it('copies code', async () => {
    const write = vi.fn(async () => {});
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: write },
      configurable: true,
    });
    await into('Invoice totals are off');
    await fireEvent.click(await screen.findByRole('button', { name: 'Copy code' }));
    expect(write).toHaveBeenCalledWith(expect.stringContaining('export function total'));
  });
  it('offers another AI and waiting at a limit', async () => {
    const client = await into('Sort the recipe folder');
    const act = vi.spyOn(client, 'act');
    await fireEvent.click(await screen.findByRole('button', { name: 'Try at 23:00' }));
    expect(act).toHaveBeenCalledWith('wait', { chat: 'recipes' });
    await fireEvent.click(await screen.findByRole('button', { name: 'Give it to Claude work' }));
    expect(act).toHaveBeenCalledWith('giveTo', {
      chat: 'recipes',
      profile: 'claude-work',
    });
  });
  it('plays live steps with seconds and stops', async () => {
    const client = await into('A page for my reading list', 'home');
    client.tick(3);
    await vi.waitFor(() =>
      expect(document.querySelector('.live li.cur')?.textContent).toMatch(
        /Writing index\.html\d+ s/,
      ),
    );
    await fireEvent.click(screen.getByRole('button', { name: /^Stop/ }));
    expect(await screen.findByRole('button', { name: 'Carry on' })).toBeTruthy();
  });
  it('shows a queued chat as waiting for a free place', async () => {
    await into('Tidy the Downloads folder', 'states');
    expect(screen.getAllByText(/Waiting for a free place/).length).toBeGreaterThan(0);
  });
  it('shows markup in an answer as text', async () => {
    await into(
      'Explain why the nightly export of every customer invoice to the accountant keeps failing on the first day of each month',
      'states',
    );
    await screen.findByText('What I found');
    expect(document.querySelector('.turns img')).toBeNull();
  });
  it('is read only while the Mac is away, with the saved time', async () => {
    await into('Invoice totals are off', 'away');
    expect(screen.getByText(/You can read, not send\. Saved \d\d:\d\d\./)).toBeTruthy();
    expect((screen.getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement).readOnly).toBe(
      true,
    );
  });
  it('gives a right click the same actions, with Archive and Undo', async () => {
    const client = await into('Notes from the talk');
    await fireEvent.contextMenu(screen.getByRole('button', { name: /Notes from the talk/ }));
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Archive' }));
    expect(await screen.findByText('Archived')).toBeTruthy();
    expect((await client.query('list', { archived: true })).map((r) => r.id)).toEqual(['notes']);
    await fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
    await vi.waitFor(async () =>
      expect(await client.query('list', { archived: true })).toEqual([]),
    );
  });
  it('hands the menu to the system where the app can', async () => {
    const client = await open();
    client.contextMenu = vi.fn();
    await fireEvent.contextMenu(screen.getAllByText('Notes from the talk')[0]!);
    expect(client.contextMenu).toHaveBeenCalled();
    expect(screen.queryByRole('menu')).toBeNull();
  });
  it('starts a new chat in a chosen folder', async () => {
    const user = userEvent.setup();
    const client = await open('quiet');
    const act = vi.spyOn(client, 'act');
    await press('†', { altKey: true, code: 'KeyT' });
    await fireEvent.click(await screen.findByRole('button', { name: /Folder/ }));
    await fireEvent.click(
      await screen
        .findByRole('menuitemcheckbox', { name: '~/Code/ledger' })
        .catch(() => screen.findByRole('menuitem', { name: '~/Code/ledger' })),
    );
    await user.type(screen.getByRole('textbox', { name: 'Message' }), 'Go{Enter}');
    expect(act).toHaveBeenCalledWith(
      'send',
      expect.objectContaining({ folder: '~/Code/ledger', text: 'Go' }),
    );
  });
});

describe('Phone', () => {
  it('opens a chat from Home, has its actions in a sheet and goes back', async () => {
    await open('quiet', true);
    await fireEvent.click(screen.getByRole('button', { name: /Notes from the talk/ }));
    await fireEvent.click(await screen.findByRole('button', { name: 'More actions' }));
    const sheet = await screen.findByRole('dialog');
    for (const label of [
      'Continue with',
      'Pin to top',
      'Mark as unread',
      'Rename',
      'Copy title',
      'Archive',
    ])
      expect(within(sheet).getByRole('button', { name: new RegExp(label) })).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'Escape' });
    await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
    expect(screen.getByRole('button', { name: /Find or ask anything/ })).toBeTruthy();
  });
  it('gives a row its actions on a long press', async () => {
    await open('home', true);
    await fireEvent.contextMenu(screen.getByRole('button', { name: /Why is the disk full/ }));
    expect(
      within(await screen.findByRole('dialog')).getByRole('button', { name: /Stop/ }),
    ).toBeTruthy();
  });
  it('begins a chat from the new chat page', async () => {
    const user = userEvent.setup();
    await open('quiet', true);
    await fireEvent.click(screen.getByRole('button', { name: /Find or ask anything/ }));
    await user.type(screen.getByRole('textbox', { name: 'Message' }), 'Count the files');
    await user.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByRole('button', { name: 'Stop' })).toBeTruthy();
  });
});

describe('a profile whose models are not known', () => {
  const bare = async (phone = false) => {
    const all = FakeClient.prototype.profiles;
    vi.spyOn(FakeClient.prototype, 'profiles').mockImplementation(async function (
      this: FakeClient,
    ) {
      const list = await all.call(this);
      return [
        ...list,
        { id: 'local', name: 'My server', harness: 'codex' as const, models: [], isDefault: false },
      ];
    });
    return open('quiet', phone);
  };
  afterEach(() => vi.restoreAllMocks());

  it('is in the @ picker, with its own default', async () => {
    const user = userEvent.setup();
    const client = await bare();
    const act = vi.spyOn(client, 'act');
    const find = screen.getByRole('textbox', { name: 'Find or ask anything' });
    await user.type(find, '@');
    await user.click(await screen.findByRole('tab', { name: 'Codex' }));
    await user.click(await screen.findByRole('option', { name: /My server.*Default/ }));
    await user.type(find, 'Tidy my desk{Enter}');
    expect(act).toHaveBeenCalledWith(
      'send',
      expect.objectContaining({ profile: 'local', model: undefined }),
    );
  });
  it('comes along from Home into a new chat on the phone', async () => {
    const user = userEvent.setup();
    await bare(true);
    await user.click(document.querySelector<HTMLElement>('[data-who="home"]')!);
    await user.click(await screen.findByRole('tab', { name: 'Codex' }));
    await user.click(await screen.findByRole('option', { name: /My server/ }));
    await user.click(screen.getByRole('button', { name: /Find or ask anything/ }));
    expect(document.querySelector('.chip[data-who="chat"]')!.textContent).toBe(
      'My server, Default',
    );
  });
  it('can be chosen on the phone', async () => {
    const user = userEvent.setup();
    await bare(true);
    await user.click(document.querySelector<HTMLElement>('[data-who="home"]')!);
    await user.click(await screen.findByRole('tab', { name: 'Codex' }));
    await user.click(await screen.findByRole('option', { name: /My server.*Default/ }));
    expect(document.querySelector('[data-who="home"]')!.textContent).toBe('My serverDefault');
  });
});

describe('the Mac’s keys', () => {
  /** Down from Home's line to the first row whose chat is as asked. */
  async function select(client: FakeClient, fits: (state: string) => boolean) {
    const rows = await client.query('list', {});
    screen.getByRole('textbox', { name: 'Find or ask anything' }).focus();
    for (let i = 0; i < 12; i++) {
      await press('ArrowDown');
      const id = document.querySelector<HTMLElement>('.row.sel')?.dataset.chat;
      const found = rows.find((r) => r.id === id);
      if (found && fits(found.state)) return found;
    }
    throw new Error('no such row');
  }
  it('shows the key hints while Option is held', async () => {
    await open();
    const root = document.documentElement;
    await press('Alt', { altKey: true });
    await vi.waitFor(() => expect(root.classList.contains('opt')).toBe(true));
    await fireEvent.keyUp(document.body, { key: 'Alt' });
    expect(root.classList.contains('opt')).toBe(false);
  });
  it('stops the selected task with Option and the full stop, after asking', async () => {
    const client = await open();
    const act = vi.spyOn(client, 'act');
    const row = await select(client, (s) => s === 'working');
    await press('≥', { code: 'Period', altKey: true });
    await vi.waitFor(() => expect(act).toHaveBeenCalledWith('stop', { chat: row.id }));
  });
  it('waits for the limit, or cancels the wait, with Option W', async () => {
    const client = await open();
    const act = vi.spyOn(client, 'act');
    const row = await select(client, (s) => s === 'limited' || s === 'waiting');
    await press('∑', { code: 'KeyW', altKey: true });
    await vi.waitFor(() =>
      expect(act).toHaveBeenCalledWith(row.state === 'waiting' ? 'cancelWait' : 'wait', {
        chat: row.id,
      }),
    );
  });
  it('gives a stuck task to another AI with Command Return', async () => {
    const client = await open();
    const act = vi.spyOn(client, 'act');
    const row = await select(client, (s) => s === 'limited' || s === 'waiting');
    await press('Enter', { metaKey: true });
    await vi.waitFor(() =>
      expect(act).toHaveBeenCalledWith('giveTo', expect.objectContaining({ chat: row.id })),
    );
  });
});

describe('a chat whose AI was removed', () => {
  // The profile of the chat is gone; the others remain.
  async function removed(phone: boolean) {
    const client = new FakeClient('home', phone ? 'android' : 'browser');
    const all = await client.profiles();
    client.profiles = async () => all.filter((p) => p.id !== 'codex');
    const act = vi.spyOn(client, 'act');
    render(App, { props: { client, phone } });
    await userEvent.click((await screen.findAllByText('Sort the recipe folder'))[0]!);
    if (!phone) await press('Enter');
    return { client, act };
  }
  for (const phone of [false, true])
    it(`says so and offers to give it on, ${phone ? 'on a phone' : 'on the Mac'}`, async () => {
      const { act } = await removed(phone);
      const box = await screen.findByRole('textbox', { name: 'Message' });
      expect(await screen.findByText('Its AI was removed.')).toBeTruthy();
      expect(document.body.textContent).not.toMatch(/\bcodex\b/);
      await userEvent.type(box, 'and the soups');
      const send = screen.getByRole('button', { name: /^Send/ });
      expect((send as HTMLButtonElement).disabled).toBe(true);
      await press('Enter');
      expect(act).not.toHaveBeenCalledWith('send', expect.anything());
      await userEvent.click(screen.getAllByRole('button', { name: /^Give it to / }).at(-1)!);
      expect(act).toHaveBeenCalledWith('giveTo', expect.anything());
      await vi.waitFor(() => expect(screen.queryByText('Its AI was removed.')).toBeNull());
    });
  it('is named after its harness on Home', async () => {
    const client = new FakeClient('home', 'browser');
    client.profiles = async () => [];
    render(App, { props: { client, phone: false } });
    await userEvent.click((await screen.findAllByText('Sort the recipe folder'))[0]!);
    await press('Escape');
    screen.getByRole('textbox', { name: 'Find or ask anything' }).focus();
    await press('ArrowDown');
    await press('ArrowDown');
    await vi.waitFor(() =>
      expect(document.querySelector('.row.sel .facts')?.textContent).toMatch(/^Codex\b/),
    );
  });
});
