import { describe, expect, it } from 'vitest';
import { overlay } from './overlay';

const page = () => {
  document.body.innerHTML =
    '<div class="lm"><main id="home"></main><nav></nav><div id="wrap"><section id="page"></section></div><div id="sheet"></div><div role="status" class="toast"></div></div>';
  const el = (s: string) => document.querySelector<HTMLElement>(s)!;
  return {
    home: el('#home'),
    nav: el('nav'),
    wrap: el('#wrap'),
    pane: el('#page'),
    sheet: el('#sheet'),
    toast: el('.toast'),
  };
};

describe('overlay', () => {
  it('makes everything under it inert, but not what is said', () => {
    const p = page();
    p.sheet.remove();
    const gone = overlay(p.pane);
    expect([p.home.inert, p.nav.inert, p.wrap.inert, p.toast.inert]).toEqual([
      true,
      true,
      false,
      false,
    ]);
    gone.destroy();
    expect([p.home.inert, p.nav.inert]).toEqual([false, false]);
  });
  it('stacks: what one covers stays inert until the last over it has gone', () => {
    const p = page();
    p.sheet.remove();
    const first = overlay(p.pane);
    p.wrap.parentElement!.append(p.sheet);
    const second = overlay(p.sheet);
    expect(p.wrap.inert).toBe(true);
    first.destroy();
    expect(p.home.inert).toBe(true);
    second.destroy();
    expect([p.home.inert, p.wrap.inert]).toEqual([false, false]);
  });
});
