// iOS has no contextmenu event: a held finger sends it, once.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { longPress } from './longpress';

let stop = () => {};
let menus = 0;
let clicks = 0;
const menu = (e: Event) => {
  menus += 1;
  e.preventDefault();
};
const press = (el: Element, type: string, more: object = {}) =>
  el.dispatchEvent(
    Object.assign(new MouseEvent(type, { bubbles: true, cancelable: true, ...more }), {
      pointerType: 'touch',
      isPrimary: true,
    }),
  );
beforeEach(() => {
  vi.useFakeTimers();
  menus = clicks = 0;
  document.body.innerHTML = '<div id="app"><button>row</button><input></div>';
  const app = document.getElementById('app')!;
  app.addEventListener('contextmenu', menu);
  app.addEventListener('click', () => clicks++);
  stop = longPress(window);
});
afterEach(() => {
  stop();
  vi.useRealTimers();
});
const row = () => document.querySelector('button')!;

describe('a long press', () => {
  it('gives the menu, and the lift does not also open the item', () => {
    press(row(), 'pointerdown');
    vi.advanceTimersByTime(700);
    expect(menus).toBe(1);
    press(row(), 'pointerup');
    press(row(), 'click');
    expect(clicks).toBe(0);
    press(row(), 'pointerdown');
    press(row(), 'pointerup');
    press(row(), 'click');
    expect(clicks).toBe(1);
  });
  it('is not one when the finger moves, lifts early or the page scrolls', () => {
    press(row(), 'pointerdown', { clientX: 10, clientY: 10 });
    press(row(), 'pointermove', { clientX: 10, clientY: 40 });
    vi.advanceTimersByTime(700);
    press(row(), 'pointerdown');
    press(row(), 'pointerup');
    vi.advanceTimersByTime(700);
    press(row(), 'pointerdown');
    window.dispatchEvent(new Event('scroll'));
    vi.advanceTimersByTime(700);
    expect(menus).toBe(0);
  });
  it('leaves text fields to the system, and a system that sends its own event to it', () => {
    press(document.querySelector('input')!, 'pointerdown');
    vi.advanceTimersByTime(700);
    expect(menus).toBe(0);
    press(row(), 'pointerdown');
    // Android sends its own first; jsdom cannot mark it trusted, so it is any other one.
    press(row(), 'contextmenu');
    vi.advanceTimersByTime(700);
    expect(menus).toBe(1);
  });
});
