import { describe, expect, it } from 'vitest';
import type { RunRow, Step } from '../lib/contract';
import { summary } from './summary';

const step = (label: string, more: Partial<Step> = {}) =>
  ({ id: label, label, kind: 'read', state: 'done', ...more }) as Step;
const run = (steps: number, more: Partial<RunRow> = {}) =>
  ({ steps, blocked: 0, began: 0, ended: 6000, ...more }) as RunRow;

describe('the work line', () => {
  it('names the steps, the time and the cost', () => {
    const usage = { usd: 0.42, estimated: false } as RunRow['usage'];
    expect(
      summary(run(3, { usage }), [
        step('Thought about it', { kind: 'think' }),
        step('Read talk.txt'),
        step('Wrote notes.md'),
      ]),
    ).toEqual({
      did: 'Read talk.txt, wrote notes.md',
      bad: '',
      halted: '',
      meta: '6 s · $0.42',
    });
  });
  it('of many names the first two and counts the rest', () => {
    const steps = ['Read a', 'Read b', 'Read c', 'Read d'].map((l) => step(l));
    expect(summary(run(4), steps).did).toBe('Read a, read b and 2 more');
  });
  it('says of the step a stop ended that it was stopped, not that it failed', () => {
    const steps = [
      step('Ran the tests', { state: 'failed', ended: 1000 }),
      step('Ran the server', { state: 'failed', ended: 5900 }),
    ];
    expect(summary(run(2, { outcome: 'stopped' }), steps)).toMatchObject({
      bad: 'Ran the tests failed',
      halted: 'Ran the server stopped',
    });
    expect(summary(run(2), steps).bad).toBe('Ran the tests failed, ran the server failed');
  });
  it('names what failed or was blocked', () => {
    const steps = [
      step('Read a'),
      step('Ran the tests', { state: 'failed' }),
      step('Fetched the page', { state: 'blocked' }),
    ];
    expect(summary(run(3), steps).bad).toBe('Ran the tests failed, fetched the page blocked');
  });
  it('gives only the number where not all steps are held, and only time and cost without any', () => {
    expect(summary(run(450), [step('Read a')]).did).toBe('450 steps');
    expect(summary(run(0), [])).toEqual({ did: '', bad: '', halted: '', meta: '6 s' });
  });
});
