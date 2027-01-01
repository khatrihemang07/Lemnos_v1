// A browser says the box has lost the focus while the page it is on is being taken away. jsdom
// says nothing then, so the test does.
import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, it, vi } from 'vitest';
import App from '../App.svelte';
import { FakeClient } from '../fake/fake';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});
afterEach(() => vi.restoreAllMocks());

it('leaving a chat with the focus in its box goes without an error', async () => {
  render(App, { props: { client: new FakeClient('home', 'android'), phone: true } });
  await screen.findAllByText('Invoice totals are off');
  const row = [...document.querySelectorAll<HTMLElement>('[data-chat]')].find((r) =>
    r.textContent?.includes('Invoice totals are off'),
  )!;
  await fireEvent.click(row);
  const box = await screen.findByRole('textbox', { name: 'Message' });
  box.focus();
  await vi.waitFor(() => expect(document.activeElement).toBe(box));

  const remove = Element.prototype.remove;
  let told = false;
  vi.spyOn(Element.prototype, 'remove').mockImplementation(function (this: Element) {
    if (!told && this.contains(box)) {
      told = true;
      box.dispatchEvent(new FocusEvent('blur'));
    }
    remove.call(this);
  });
  const errors: unknown[] = [];
  const heard = (e: ErrorEvent) => {
    e.preventDefault();
    errors.push(e.error);
  };
  window.addEventListener('error', heard);
  await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
  await vi.waitFor(() => expect(box.isConnected).toBe(false));
  window.removeEventListener('error', heard);
  expect(told).toBe(true);
  expect(errors).toEqual([]);
});
