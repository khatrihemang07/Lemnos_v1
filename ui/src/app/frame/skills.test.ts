import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../App.svelte';
import { FakeClient } from '../fake/fake';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});
beforeEach(() => localStorage.clear());

async function open() {
  const client = new FakeClient('home', 'mac');
  render(App, { props: { client, phone: false } });
  await screen.findAllByText('Invoice totals are off');
  const line = screen.getByRole<HTMLInputElement>('textbox', { name: 'Find or ask anything' });
  line.focus();
  return { client, line, user: userEvent.setup(), act: vi.spyOn(client, 'act') };
}
const list = () => screen.queryByRole('listbox', { name: 'Skills' });

describe('skills on Home', () => {
  it('open on /, are picked with Return and sent as a skill from the chosen folder', async () => {
    const { user, line, act } = await open();
    await user.type(line, '/');
    await vi.waitFor(() => expect(list()).toBeTruthy());
    await user.type(line, 'td{Enter}');
    expect(line.value).toBe('/tdd ');
    expect(act).not.toHaveBeenCalled();
    await user.type(line, 'the totals{Enter}');
    await vi.waitFor(() =>
      expect(act).toHaveBeenCalledWith(
        'send',
        expect.objectContaining({
          text: '/tdd the totals',
          skill: 'tdd',
          folder: '~/Lemnos',
          model: 'Opus 5.6',
        }),
      ),
    );
  });
  it('Escape closes and keeps the text, and a path is left as typed', async () => {
    const { user, line } = await open();
    await user.type(line, '/td');
    await vi.waitFor(() => expect(list()).toBeTruthy());
    await user.keyboard('{Escape}');
    expect(list()).toBeNull();
    expect(line.value).toBe('/td');
    await user.clear(line);
    await user.type(line, '/tmp/a.txt');
    expect(list()).toBeNull();
  });
  it('keeps control characters out of the line', async () => {
    const { user, line } = await open();
    await user.type(line, 'a\u0013b');
    expect(line.value).toBe('ab');
  });
});

describe('Home', () => {
  it('reads a chat only once the selection rests on it', async () => {
    const { client, user } = await open();
    const query = vi.spyOn(client, 'query');
    const read = () => query.mock.calls.filter(([name]) => name === 'chat').map(([, i]) => i);
    await user.keyboard('{ArrowDown}{ArrowDown}');
    expect(read()).toEqual([]);
    await vi.waitFor(() => expect(document.querySelector('.row.open .facts')).toBeTruthy());
    expect(read()).toEqual([{ id: 'recipes' }]);
  });
  it('offers recent folders for the line', async () => {
    const { user } = await open();
    await user.click(screen.getByRole('button', { name: 'Work folder: ~/Lemnos' }));
    await user.click(await screen.findByRole('menuitemcheckbox', { name: '~/Code/ledger' }));
    expect(screen.getByRole('button', { name: 'Work folder: ~/Code/ledger' })).toBeTruthy();
  });
});
