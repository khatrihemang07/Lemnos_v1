// The chat's top row, its work line and what never gets into its box.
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

async function open(title = 'Invoice totals are off') {
  const client = new FakeClient('home', 'browser');
  render(App, { props: { client, phone: false } });
  await screen.findAllByText(title);
  await fireEvent.click(screen.getByRole('button', { name: /^Chat(,|$)/ }));
  await fireEvent.click(
    [...document.querySelectorAll<HTMLElement>('[data-chat]')].find((r) =>
      r.textContent?.includes(title),
    )!,
  );
  await screen.findByRole('textbox', { name: 'Message' });
  return client;
}
const panel = () => screen.queryByRole('complementary', { name: 'What it did' });

describe('the top row', () => {
  it('keeps one New chat and one panel button, list shown or hidden', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: 'Hide chats' }));
    expect(screen.getAllByRole('button', { name: /^New chat/ })).toHaveLength(1);
    expect(screen.getByRole('heading', { name: 'Chats' })).toBeTruthy();
    expect(
      screen.getByRole('button', { name: 'Show What it did' }).getAttribute('aria-expanded'),
    ).toBe('false');
  });
  it('slides the panel over a narrow chat, and the same button or key closes it', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: 'Show What it did' }));
    expect(panel()).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Hide What it did' }));
    expect(panel()).toBeNull();
    const key = () =>
      fireEvent.keyDown(document.body, { key: '∫', code: 'KeyB', metaKey: true, altKey: true });
    await key();
    expect(panel()).toBeTruthy();
    await key();
    expect(panel()).toBeNull();
  });
  it('dims the panel button in a new chat', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: /^New chat/ }));
    expect(
      (screen.getByRole('button', { name: 'Show What it did' }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });
});

describe('the conversation', () => {
  it('folds a finished run to a line that opens to its steps', async () => {
    await open();
    const turns = document.querySelector<HTMLElement>('.turns')!;
    expect(screen.queryByText(/See what it did/)).toBeNull();
    const [line] = await vi.waitFor(() => {
      const all = within(turns).getAllByRole('button', { expanded: false });
      expect(all.length).toBeGreaterThan(0);
      return all;
    });
    await fireEvent.click(line!);
    expect(line!.getAttribute('aria-expanded')).toBe('true');
    expect(line!.parentElement!.querySelectorAll('.tl li').length).toBeGreaterThan(0);
  });
  it('never takes a control character into the box', async () => {
    await open();
    const box = screen.getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement;
    await fireEvent.input(box, { target: { value: 'save\u0013 this\nnow' } });
    expect(box.value).toBe('save this\nnow');
  });
  it('offers to go to the latest only while you read above', async () => {
    await open();
    const talk = document.querySelector<HTMLElement>('.talk')!;
    const button = document.querySelector<HTMLButtonElement>('.latest')!;
    expect(button.getAttribute('aria-label')).toBe('Go to the latest');
    expect(button.hasAttribute('inert')).toBe(true);
    Object.defineProperty(talk, 'scrollHeight', { value: 2000, configurable: true });
    talk.scrollTop = 2000;
    await fireEvent.scroll(talk);
    // A note below took room before the scroll was told of: nobody scrolled away.
    Object.defineProperty(talk, 'scrollHeight', { value: 2100, configurable: true });
    await fireEvent.scroll(talk);
    expect(button.hasAttribute('inert')).toBe(true);
    Object.defineProperty(talk, 'scrollHeight', { value: 2000, configurable: true });
    talk.scrollTop = 0;
    await fireEvent.scroll(talk);
    expect(button.hasAttribute('inert')).toBe(false);
    talk.scrollTo = undefined as never;
    await fireEvent.click(button);
    expect(talk.scrollTop).toBe(2000);
  });
});
