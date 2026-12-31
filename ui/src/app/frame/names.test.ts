// What a screen reader is told of a button that carries a dot or a count.
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeAll, describe, expect, it } from 'vitest';
import App from '../App.svelte';
import { FakeClient, type Mode } from '../fake/fake';
import type { ChatRow } from '../lib/contract';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});

/** The pretend chats, with only `needing` of them in need of you. */
async function open(needing: number, phone: boolean, mode: Mode = 'home') {
  const client = new FakeClient(mode, phone ? 'android' : 'browser');
  const query = client.query.bind(client);
  client.query = (async (name: 'list', input: { archived?: boolean }) => {
    const answer = await query(name, input);
    if ((name as string) !== 'list' || input.archived) return answer;
    let left = needing;
    for (const row of answer as ChatRow[]) {
      if (row.state === 'working' || row.state === 'queued') continue;
      const needs = left > 0;
      if (needs) left--;
      Object.assign(row, { state: needs ? 'failed' : 'idle', unread: false });
    }
    return answer;
  }) as never;
  render(App, { props: { client, phone } });
  await screen.findAllByText('Invoice totals are off');
}
const places = () =>
  [...document.querySelector('nav[aria-label=Places]')!.querySelectorAll('button')].map((b) =>
    b.getAttribute('aria-label'),
  );

describe.each([
  ['dock', false],
  ['phone bar', true],
])('the %s', (_, phone) => {
  it.each([
    [0, 'Chat'],
    [1, 'Chat, 1 needs you'],
    [3, 'Chat, 3 need you'],
  ])('with %i in need of you names Chat "%s"', async (n, name) => {
    await open(n, phone);
    expect(places()).toEqual(['Home', name, 'Activity', 'Analysis']);
    const mark = document.querySelector('nav .badge, nav .need-dot');
    expect(!!mark).toBe(n > 0);
    if (mark) expect(mark.getAttribute('aria-hidden')).toBe('true');
  });
});

describe('the button that shows the hidden chat list', () => {
  it('says what its dot stands for', async () => {
    await open(1, false);
    await fireEvent.click(screen.getAllByText('Invoice totals are off')[0]!);
    await fireEvent.click(await screen.findByRole('button', { name: 'Hide chats' }));
    expect(await screen.findByRole('button', { name: 'Show chats, 1 needs you' })).toBeTruthy();
  });
});
