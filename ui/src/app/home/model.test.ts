import { describe, expect, it } from 'vitest';
import { message, row, run, view } from '../lib/testing';
import { opened } from './model';

describe('the opened row', () => {
  it('never says the title or the answer twice', () => {
    const c = row({ title: 'Sort the folder', latest: 'Sorted.' });
    const v = view({
      messages: [message({ text: 'Sort the folder.' }), message({ from: 'ai', text: 'Sorted.' })],
    });
    expect(opened(c, v, 'Claude')).toMatchObject({ ask: undefined, answer: 'Sorted.' });
  });
  it('says the whole question where it says more, and the facts in one line', () => {
    const v = view({
      messages: [message({ text: 'Sort the folder by date, please.' })],
      runs: [
        run({
          began: 0,
          ended: 6000,
          steps: 2,
          usage: {
            input: 1,
            cacheRead: 0,
            cacheWrite: 0,
            output: 1,
            usd: 0.42,
            estimated: false,
          },
        }),
      ],
    });
    const o = opened(row({ title: 'Sort the folder', state: 'working' }), v, 'Claude');
    expect(o.ask).toBe('Sort the folder by date, please.');
    expect(o.answer).toBeUndefined();
    expect(o.facts).toEqual(['Claude', 'Default', '6 s', '2 steps', '$0.42']);
  });
});
