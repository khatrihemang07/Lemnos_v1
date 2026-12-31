// A question from the AI: seen as needing you, answered by press or key, folded to one line.
import { fireEvent, render, screen, within } from '@testing-library/svelte';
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

const TITLE = 'Plan the team breakfast';
async function open(phone = false) {
  const client = new FakeClient('asks', phone ? 'android' : 'browser');
  render(App, { props: { client, phone } });
  await fireEvent.click((await screen.findAllByText(TITLE))[0]!);
  await screen.findByRole('group', { name: 'Which day should the breakfast be?' });
  return client;
}
const row = async (c: FakeClient) => (await c.query('list', {})).find((r) => r.id === 'breakfast')!;
const answerButton = () => screen.getByRole<HTMLButtonElement>('button', { name: /^Answer/ });

describe.each([
  ['Mac', false],
  ['phone', true],
])('a question on the %s', (_, phone) => {
  it('is answered by choosing, and folds to one line each', async () => {
    const c = await open(phone);
    expect(screen.getAllByText('It has a question').length).toBeGreaterThan(0);
    expect(answerButton().disabled).toBe(true);
    await fireEvent.click(screen.getByRole('radio', { name: /Thursday/ }));
    expect(answerButton().disabled).toBe(true);
    await fireEvent.click(screen.getByRole('checkbox', { name: /Fruit/ }));
    await fireEvent.input(screen.getAllByRole('textbox', { name: /own words/ })[1]!, {
      target: { value: 'Juice' },
    });
    await fireEvent.click(answerButton());
    await vi.waitFor(async () => expect((await row(c)).asks).toBeUndefined());
    await screen.findByText('What should be on the table? Fruit, Juice');
    expect(screen.queryByRole('button', { name: /^Answer/ })).toBeNull();
  });
});

describe('the keys on the Mac', () => {
  const press = (code: string, key: string) =>
    fireEvent.keyDown(document.activeElement ?? document.body, { code, key });

  it('chooses with numbers and answers with Return', async () => {
    const c = await open();
    (document.activeElement as HTMLElement | null)?.blur();
    await press('Digit2', '2');
    expect(screen.getByRole<HTMLInputElement>('radio', { name: /Thursday/ }).ariaChecked).toBe(
      'true',
    );
    // The numbers move on to the next question.
    await press('Digit1', '1');
    await press('Digit3', '3');
    await press('Enter', 'Enter');
    await vi.waitFor(async () => expect((await row(c)).asks).toBeUndefined());
    await screen.findByText('What should be on the table? Bread and cheese, Pastries');
  });
  it('leaves numbers to a message being written', async () => {
    await open();
    const box = screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Message' });
    await fireEvent.input(box, { target: { value: 'At ' } });
    box.focus();
    await press('Digit2', '2');
    expect(screen.getByRole('radio', { name: /Thursday/ }).getAttribute('aria-checked')).toBe(
      'false',
    );
  });
  it('does not say so when the question was withdrawn', async () => {
    const c = await open();
    const asks = (await row(c)).asks!;
    // No answers is what a withdrawn question leaves, with the work going on.
    await c.act('answer', { chat: 'breakfast', id: asks.id, answers: [] });
    await screen.findByText('Which day should the breakfast be? Not answered');
    await new Promise((r) => setTimeout(r, 50));
    expect(screen.queryByText('Answered on another device.')).toBeNull();
  });
  it('says so when another device answered first', async () => {
    const c = await open();
    const asks = (await row(c)).asks!;
    await c.act('answer', { chat: 'breakfast', id: asks.id, answers: [['Tuesday'], ['Fruit']] });
    await screen.findByText('Answered on another device.');
  });
});

describe('an unsent answer', () => {
  it('is still there after another chat', async () => {
    await open();
    await fireEvent.click(screen.getByRole('radio', { name: /Thursday/ }));
    await fireEvent.input(screen.getAllByRole('textbox', { name: /own words/ })[1]!, {
      target: { value: 'Juice' },
    });
    const go = (name: string) =>
      fireEvent.click(
        [...document.querySelectorAll<HTMLElement>('.item')].find((r) =>
          r.textContent?.includes(name),
        )!,
      );
    const other = [...document.querySelectorAll<HTMLElement>('.item')].find(
      (r) => !r.textContent?.includes(TITLE),
    )!;
    await fireEvent.click(other);
    await vi.waitFor(() => expect(screen.queryByRole('radio', { name: /Thursday/ })).toBeNull());
    await go(TITLE);
    const radio = await screen.findByRole('radio', { name: /Thursday/ });
    expect(radio.getAttribute('aria-checked')).toBe('true');
    expect(
      screen.getAllByRole<HTMLInputElement>('textbox', { name: /own words/ })[1]!.value,
    ).toBe('Juice');
  });
});

describe('a message sent in mid-work', () => {
  it('says it will be seen, or that it waits, and Send says which', async () => {
    const client = new FakeClient('home', 'browser');
    render(App, { props: { client, phone: false } });
    await fireEvent.click((await screen.findAllByText('Invoice totals are off'))[0]!);
    const box = await screen.findByRole('textbox', { name: 'Message' });
    await fireEvent.input(box, { target: { value: 'And one more' } });
    expect(screen.queryByRole('button', { name: /^Send next/ })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: /^Send/ }));
    await screen.findByText('Sent, it will see this at its next step');
    await fireEvent.click(
      [...document.querySelectorAll<HTMLElement>('.item')].find((r) =>
        r.textContent?.includes('Why is the disk full?'),
      )!,
    );
    await fireEvent.input(box, { target: { value: 'And the other disk' } });
    await fireEvent.click(await screen.findByRole('button', { name: /^Send next/ }));
    await screen.findByText('Waits until this is done');
  });
});

describe('an open tool', () => {
  it('is said quietly, explained, and closed', async () => {
    const client = new FakeClient('quiet', 'browser');
    render(App, { props: { client, phone: false } });
    await fireEvent.click((await screen.findAllByText('A page for my reading list'))[0]!);
    await fireEvent.click(await screen.findByRole('button', { name: 'Open' }));
    const dialog = screen.getByRole('dialog');
    expect(dialog.textContent).toContain(
      'Codex stays open for 10 minutes. Close it to free memory.',
    );
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Close Codex' }));
    await vi.waitFor(() => expect(screen.queryByRole('button', { name: 'Open' })).toBeNull());
  });
});

describe('a question taller than the view', () => {
  it('is shown from its beginning', async () => {
    const height = vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockReturnValue(1000);
    const client = vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(400);
    const rect = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: Element,
    ) {
      // The view starts at 0, the question 500 px above its end.
      const top = this.classList.contains('question')
        ? 500 - this.closest('.talk')!.scrollTop
        : 0;
      return { top, bottom: top, left: 0, right: 0, width: 0, height: 0 } as DOMRect;
    });
    await open();
    await vi.waitFor(() => expect(document.querySelector('.talk')!.scrollTop).toBe(462));
    for (const spy of [height, client, rect]) spy.mockRestore();
  });
});
