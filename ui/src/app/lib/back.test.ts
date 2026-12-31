import { describe, expect, it, vi } from 'vitest';
import { Back } from './back';

const fake = () => {
  const h = { depth: 0, listeners: [] as ((d: number) => void)[] };
  return {
    h,
    history: {
      push: () => ++h.depth,
      back: (n: number) => {
        h.depth -= n;
        queueMicrotask(() => {
          for (const l of h.listeners) l(h.depth);
        });
      },
      listen: (l: (d: number) => void) => h.listeners.push(l),
    },
  };
};

describe('Back', () => {
  it('closes the top layer on the system back, one at a time', () => {
    const { h, history } = fake();
    const back = new Back(history);
    const chat = vi.fn();
    const sheet = vi.fn();
    back.push(chat);
    back.push(sheet);
    h.depth = 1;
    for (const l of h.listeners) l(1);
    expect(sheet).toHaveBeenCalled();
    expect(chat).not.toHaveBeenCalled();
  });
  it('rewinds history when a layer leaves the screen by itself', async () => {
    const { h, history } = fake();
    const back = new Back(history);
    const chat = vi.fn();
    const drop = back.push(chat);
    drop();
    await Promise.resolve();
    // It is gone already: closing it again would act on the screen that replaced it.
    expect(chat).not.toHaveBeenCalled();
    expect(h.depth).toBe(0);
  });
  it('can push again while a rewind is under way', async () => {
    const { h, history } = fake();
    const back = new Back(history);
    const drop = back.push(vi.fn());
    drop();
    const next = vi.fn();
    back.push(next);
    await Promise.resolve();
    await Promise.resolve();
    expect(h.depth).toBe(1);
    expect(next).not.toHaveBeenCalled();
  });
});
