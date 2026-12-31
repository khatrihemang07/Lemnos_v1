import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { fakeClient } from '../activity/fake';
import { fakeEngine } from './fake';
import Settings from './Settings.svelte';

const open = async (over: { phone?: boolean; fail?: boolean } = {}) => {
  const { client, acts } = fakeClient();
  const { engine, calls } = fakeEngine(over);
  const toast = vi.fn();
  const onsettings = vi.fn();
  const ask = vi.fn();
  const onprofiles = vi.fn();
  const view = render(Settings, {
    client,
    engine,
    phone: !!over.phone,
    toast,
    onsettings,
    ask,
    onprofiles,
  });
  if (!over.fail) await screen.findByText('Claude work is the default');
  return { ...view, calls, acts, toast, onsettings, ask, onprofiles };
};
const go = async (name: string) =>
  fireEvent.click(screen.getByRole('button', { name: new RegExp(`^${name}`) }));
const sent = (calls: [string, unknown][], method: string) =>
  calls.filter((c) => c[0] === method).map((c) => c[1]);
const type = (label: string | RegExp, value: string) =>
  fireEvent.input(screen.getByLabelText(label, { selector: 'input:not([type=radio])' }), {
    target: { value },
  });

describe('Settings', () => {
  it('saves a switch and tells the frame', async () => {
    const { calls, onsettings } = await open();
    await fireEvent.click(screen.getByRole('switch', { name: 'Open at login' }));
    await waitFor(() =>
      expect(sent(calls, 'settings_set')).toEqual([{ patch: { openAtLogin: false } }]),
    );
    expect(onsettings).toHaveBeenCalledWith(expect.objectContaining({ openAtLogin: false }));
  });

  it('adds a second Claude account by config folder', async () => {
    const { calls } = await open();
    await go('AI');
    await go('Add a profile');
    await fireEvent.click(screen.getByRole('button', { name: 'Add profile' }));
    expect(screen.getByText('Give it a name.')).toBeTruthy();
    await type(/^Name/, 'Claude school');
    await fireEvent.click(screen.getByRole('radio', { name: 'Config folder' }));
    await type(/^Config folder/, '~/.claude-school');
    await fireEvent.click(screen.getByRole('button', { name: 'Add profile' }));
    await waitFor(() => expect(sent(calls, 'ai_connection_save')).toHaveLength(1));
    expect(sent(calls, 'ai_connection_save')[0]).toMatchObject({
      draft: {
        id: null,
        name: 'Claude school',
        key: null,
        target: { tool: 'claude', config_folder: '~/.claude-school', token_file: null },
      },
    });
    await screen.findByText('Config folder ~/.claude-school');
  });

  it('adds your own address, marked as answering only', async () => {
    const { calls } = await open();
    await go('AI');
    await go('Add your own address');
    expect(screen.getByText(/It only answers/)).toBeTruthy();
    await type(/^Name/, 'My server');
    await type(/^Address/, 'https://example.com/v1');
    await type(/^Key/, 'sk-invented');
    await fireEvent.click(screen.getByRole('button', { name: 'Add address' }));
    await screen.findByText('https://example.com/v1, answers only');
    expect(sent(calls, 'ai_connection_save')[0]).toMatchObject({
      draft: { key: 'sk-invented', target: { kind: 'endpoint' } },
    });
  });

  it('tests, makes default, and renames and removes from the menu with undo', async () => {
    const { calls, toast, container, ask } = await open();
    await go('AI');
    await fireEvent.click(screen.getByRole('button', { name: 'Test Codex' }));
    await screen.findByText('· Works');
    await fireEvent.click(screen.getByRole('button', { name: 'Make Codex the default' }));
    await waitFor(() => expect(sent(calls, 'ai_default_set')).toEqual([{ id: 'codex' }]));
    await fireEvent.contextMenu(container.querySelector('[data-prof="home"]')!);
    await fireEvent.click(
      within(screen.getByRole('menu')).getByRole('menuitem', { name: 'Rename' }),
    );
    const sheet = screen.getByRole('dialog');
    await fireEvent.input(within(sheet).getByRole('textbox'), { target: { value: 'Claude side' } });
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Save' }));
    await screen.findByText('Claude side');
    await fireEvent.contextMenu(container.querySelector('[data-prof="home"]')!);
    await fireEvent.click(
      within(screen.getByRole('menu')).getByRole('menuitem', { name: 'Remove' }),
    );
    expect(sent(calls, 'ai_connection_remove')).toEqual([]);
    ask.mock.calls[0]![0].run('');
    await waitFor(() => expect(screen.queryByText('Claude side')).toBeNull());
    const undo = toast.mock.calls.find((c) => c[0] === 'Claude side removed')![1];
    undo();
    await screen.findByText('Claude side');
  });

  it('says when the profiles changed, so every page reads them again', async () => {
    const { onprofiles } = await open();
    await go('AI');
    expect(onprofiles).not.toHaveBeenCalled();
    await fireEvent.click(screen.getAllByRole('button', { name: /^Make .* the default$/ })[0]!);
    await waitFor(() => expect(onprofiles).toHaveBeenCalled());
  });

  it('asks before removing a profile, and says what goes and what stays', async () => {
    const { calls, ask, container } = await open();
    await go('AI');
    const removing = async (id: string) => {
      await fireEvent.contextMenu(container.querySelector(`[data-prof="${id}"]`)!);
      await fireEvent.click(
        within(screen.getByRole('menu')).getByRole('menuitem', { name: 'Remove' }),
      );
      return ask.mock.calls.at(-1)![0];
    };
    expect(await removing('codex')).toMatchObject({
      title: 'Remove Codex?',
      confirm: 'Remove',
      danger: true,
      text: 'Its chats stay. Give them to another AI to carry on.',
    });
    expect((await removing('work')).text).toBe(
      'Its chats stay. Give them to another AI to carry on. Claude personal becomes the default.',
    );
    expect(sent(calls, 'ai_connection_remove')).toEqual([]);
  });

  it('asks on the phone too', async () => {
    const { calls, ask } = await open({ phone: true });
    await go('AI');
    await fireEvent.click(screen.getByRole('button', { name: /^Codex/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'Remove' }));
    expect(ask.mock.calls[0]![0].title).toBe('Remove Codex?');
    expect(sent(calls, 'ai_connection_remove')).toEqual([]);
  });

  it('does what the phone sheet of a profile offers', async () => {
    const { calls } = await open({ phone: true });
    await go('AI');
    await fireEvent.click(screen.getByRole('button', { name: /^Codex/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'Make default' }));
    await waitFor(() => expect(sent(calls, 'ai_default_set')).toEqual([{ id: 'codex' }]));
    await fireEvent.click(screen.getByRole('button', { name: /^Claude personal/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'Rename' }));
    expect(screen.getByRole('dialog', { name: 'Rename profile' })).toBeTruthy();
  });

  it('adds an address that wants no key', async () => {
    const { calls } = await open();
    await go('AI');
    await go('Add your own address');
    await type(/^Name/, 'Local');
    await type(/^Address/, 'http://127.0.0.1:8080/v1');
    expect(screen.getByLabelText('Key (optional)')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Add address' }));
    await waitFor(() => expect(sent(calls, 'ai_connection_save')).toHaveLength(1));
    expect(sent(calls, 'ai_connection_save')[0]).toMatchObject({ draft: { key: null } });
  });

  it('says a removed key is deleted', async () => {
    const { ask, container } = await open();
    await go('AI');
    await go('Add your own address');
    await type(/^Name/, 'My server');
    await type(/^Address/, 'https://example.com/v1');
    await type(/^Key/, 'sk-invented');
    await fireEvent.click(screen.getByRole('button', { name: 'Add address' }));
    await screen.findByText('https://example.com/v1, answers only');
    await fireEvent.click(screen.getByRole('button', { name: 'More for My server' }));
    await fireEvent.click(
      within(screen.getByRole('menu')).getByRole('menuitem', { name: 'Remove' }),
    );
    expect(ask.mock.calls[0]![0].text).toBe(
      'Its key is deleted from this Mac. Its chats stay. Give them to another AI to carry on.',
    );
    expect(container).toBeTruthy();
  });

  it('has a visible menu for each profile and device on the Mac', async () => {
    const { calls } = await open();
    await go('AI');
    await fireEvent.click(screen.getByRole('button', { name: 'More for Codex' }));
    const names = () =>
      [...screen.getByRole('menu').querySelectorAll('button b')].map((b) => b.textContent);
    expect(names()).toEqual(['Make default', 'Rename', 'Remove']);
    const item = (name: string) => within(screen.getByRole('menu')).getByText(name);
    await fireEvent.click(item('Make default'));
    await waitFor(() => expect(sent(calls, 'ai_default_set')).toEqual([{ id: 'codex' }]));
    await go('Devices');
    await fireEvent.click(screen.getByRole('button', { name: 'More for Pixel' }));
    expect(names()).toEqual(['Rename', 'Remove']);
    await fireEvent.click(item('Remove'));
    expect(screen.getByText('Remove Pixel?')).toBeTruthy();
    expect(sent(calls, 'device_remove')).toEqual([]);
  });

  it('confirms before removing a device, and renames one on a phone', async () => {
    const { calls } = await open({ phone: true });
    await go('Devices');
    await fireEvent.click(screen.getByRole('button', { name: 'Remove Pixel' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(sent(calls, 'device_remove')).toEqual([]);
    await fireEvent.click(screen.getByRole('button', { name: 'Rename Pixel' }));
    const sheet = screen.getByRole('dialog');
    await fireEvent.input(within(sheet).getByRole('textbox'), { target: { value: 'ipad' } });
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Save' }));
    expect(within(sheet).getByRole('alert').textContent).toBe('That name is already used.');
    await fireEvent.input(within(sheet).getByRole('textbox'), { target: { value: 'Phone' } });
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Save' }));
    await screen.findByText('Phone');
  });

  it('pairs with a code that runs out in two minutes, and cancels on close', async () => {
    const { calls } = await open();
    await go('Devices');
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    await go('Pair a device');
    await screen.findByText('4821 0937');
    expect(screen.getByText('Works for 2:00')).toBeTruthy();
    await vi.advanceTimersByTimeAsync(120_000);
    await screen.findByText('This code has ended. Get a new one.');
    expect(screen.queryByText('4821 0937')).toBeNull();
    await fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    await waitFor(() => expect(sent(calls, 'device_pair_cancel')).toHaveLength(1));
    vi.useRealTimers();
  });

  it('deletes all only after "delete" is typed', async () => {
    const { acts } = await open();
    await go('Data and privacy');
    await go('Delete all');
    const sheet = screen.getByRole('dialog');
    const button = within(sheet).getByRole<HTMLButtonElement>('button', { name: 'Delete all' });
    expect(button.disabled).toBe(true);
    await fireEvent.input(within(sheet).getByRole('textbox'), { target: { value: ' Delete ' } });
    expect(button.disabled).toBe(false);
    await fireEvent.click(button);
    await waitFor(() => expect(acts).toEqual([['deleteAll', {}]]));
  });

  it('finds a setting and takes you to it', async () => {
    await open();
    const box = screen.getByRole('searchbox', { name: 'Find a setting' });
    await fireEvent.input(box, { target: { value: 'motion' } });
    box.focus();
    await fireEvent.keyDown(box, { key: 'Enter' });
    await waitFor(() =>
      expect(document.activeElement?.closest('[data-row]')?.getAttribute('data-row')).toBe(
        'reduceMotion',
      ),
    );
  });

  it('finds a setting on a phone too', async () => {
    await open({ phone: true });
    await fireEvent.input(screen.getByRole('searchbox', { name: 'Find a setting' }), {
      target: { value: 'theme' },
    });
    await fireEvent.click(screen.getByRole('button', { name: /^Theme/ }));
    await screen.findByRole('radio', { name: 'Light' });
  });

  it('moves through sections with arrows', async () => {
    await open();
    const nav = screen.getByRole('button', { name: /^General/ });
    nav.focus();
    await fireEvent.keyDown(nav, { key: 'ArrowDown' });
    await waitFor(() => expect(document.activeElement?.getAttribute('data-k')).toBe('go-look'));
  });

  it('says when the engine cannot be reached', async () => {
    await open({ fail: true });
    expect(await screen.findByRole('alert')).toBeTruthy();
  });
});

describe('Mac access', () => {
  const show = (kind: 'mac' | 'android' | 'browser') => {
    const { client } = fakeClient();
    const access = {
      status: vi.fn(async () => ({
        fullDisk: false,
        accessibility: true,
        screenRecording: false,
      })),
      open: vi.fn(async () => {}),
      onChanged: () => () => {},
    };
    render(Settings, {
      client: Object.assign(client, { access, device: () => ({ kind, away: false }) }),
      engine: fakeEngine({}).engine,
      phone: kind === 'android',
      start: 'data',
    });
    return access;
  };

  it('shows what is on, and opens the list of what is off', async () => {
    const access = show('mac');
    await screen.findByRole('heading', { name: 'Mac access' });
    expect(screen.queryByRole('button', { name: 'Open settings for Accessibility' })).toBeNull();
    expect(screen.getByText(/System & App Protection Override/)).toBeTruthy();
    await fireEvent.click(
      screen.getByRole('button', { name: 'Open settings for Screen Recording' }),
    );
    expect(access.open).toHaveBeenCalledWith('screenRecording');
  });

  it.each(['android', 'browser'] as const)('is not there on %s', async (kind) => {
    const access = show(kind);
    await screen.findByText('What is stored');
    expect(screen.queryByText('Mac access')).toBeNull();
    expect(access.status).not.toHaveBeenCalled();
  });
});
