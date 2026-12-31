// Under a message of yours the page says what its header says, and no other thing.

import { fireEvent } from '@testing-library/dom';
import { render, screen, within } from '@testing-library/svelte';
import { beforeAll, describe, expect, it } from 'vitest';
import App from '../App.svelte';
import { FakeClient } from '../fake/fake';
import type { ChatRow, ChatState, ChatView } from '../lib/contract';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});

const TITLE = 'Notes from the talk';
const ASK = 'And one more thing';

/** The chat in one state, with a message not yet taken up, of the working run or of none. */
async function open(state: ChatState, run: 'its own' | 'none', phone: boolean) {
  const client = new FakeClient('quiet', phone ? 'android' : 'browser');
  const query = client.query.bind(client);
  client.query = (async (name: 'chat' | 'list', input: { id?: string }) => {
    const answer = await query(name, input as never);
    if (name === 'list')
      for (const row of answer as unknown as ChatRow[]) if (row.id === 'notes') row.state = state;
    if (name === 'chat' && input.id === 'notes') {
      const view = answer as unknown as ChatView;
      view.chat.state = state;
      const at = Date.now();
      view.messages.push({
        id: 'new',
        rev: view.rev,
        from: 'user',
        text: ASK,
        at,
        run: run === 'its own' ? 'now' : undefined,
        state: 'sent',
        cut: false,
      });
      if (state === 'working')
        view.runs.push({ ...view.runs[0]!, id: 'now', outcome: 'working', began: at, steps: 0 });
    }
    return answer;
  }) as never;
  render(App, { props: { client, phone } });
  await fireEvent.click((await screen.findAllByText(TITLE))[0]!);
  await screen.findAllByText(ASK);
  return document.querySelector<HTMLElement>(phone ? '.page' : '.conv')!;
}

const UNDER = /Waiting|Starting|taken up/;
const under = () => document.querySelector('.turns .queued')?.textContent?.trim() ?? '';
// The Mac's header is the top row, beside the conversation rather than in it.
const header = (page: HTMLElement) =>
  (page.querySelector('.head .txt span') ?? document.querySelector('.chead .state'))!.textContent;

describe.each([
  ['Mac', false],
  ['phone', true],
])('a message not yet taken up, on the %s', (_, phone) => {
  it('says only what the header says while its own run starts', async () => {
    const page = await open('working', 'its own', phone);
    expect(header(page)).toContain('Working');
    expect(within(page).queryByText(UNDER)).toBeNull();
    expect(under()).toBe('');
  });
  it('waits to be taken up behind a run that began before it', async () => {
    await open('working', 'none', phone);
    expect(under()).toBe('Waiting to be taken up');
  });
  it('waits for a free place, as the header does, while the chat is queued', async () => {
    const page = await open('queued', 'none', phone);
    expect(header(page)).toContain('Waiting for a free place');
    expect(under()).toBe('Waiting for a free place');
  });
  it('offers to carry on after a run that failed before the harness started', async () => {
    const page = await open('failed', 'none', phone);
    expect(header(page)).toContain('Did not finish');
    expect(under()).toMatch(/^Waiting: not taken up yet\s*Carry on$/);
  });
});
