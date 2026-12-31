import { describe, expect, it } from 'vitest';
import { merge, turns } from './conversation';
import { message, run, step, view } from './testing';

describe('merge', () => {
  it('adds what is new and replaces what changed', () => {
    const old = view({
      rev: 4,
      messages: [message(), message({ id: 'm2', from: 'ai', text: 'Ha', rev: 3 })],
      steps: [step()],
    });
    const next = merge(
      old,
      view({
        rev: 7,
        messages: [message({ id: 'm2', from: 'ai', text: 'Half', rev: 6 })],
        steps: [step({ id: 's2', rev: 7 })],
      }),
    );
    expect(next.rev).toBe(7);
    expect(next.messages.map((m) => m.text)).toEqual(['Hello', 'Half']);
    expect(next.steps.map((s) => s.id)).toEqual(['s1', 's2']);
  });
});

describe('turns', () => {
  it('gives each answer its run, steps and reported files', () => {
    const list = turns(
      view({
        messages: [message(), message({ id: 'm2', from: 'ai', run: 'r1', at: 3 })],
        runs: [run({ files: ['a.ts', 'b.ts'] })],
        steps: [
          step({ files: [{ path: 'a.ts', added: 1, removed: 2, diff: '+x' }] }),
          step({ id: 's2', files: [{ path: 'a.ts', added: 3 }] }),
        ],
      }),
    );
    expect(list).toHaveLength(2);
    expect(list[1]?.steps).toHaveLength(2);
    expect(list[1]?.files).toEqual([
      { path: 'a.ts', added: 4, removed: 2, diff: '+x' },
      { path: 'b.ts' },
    ]);
  });
  it('shows a run that has no words yet, after the message it answers', () => {
    const list = turns(
      view({
        messages: [message(), message({ id: 'm3', at: 10, text: 'And then' })],
        runs: [run({ outcome: 'working' })],
        steps: [step({ state: 'working' })],
      }),
    );
    expect(list.map((t) => t.message?.text ?? t.run?.id)).toEqual(['Hello', 'r1', 'And then']);
  });
  it('shows a run once even with two answers, on its last one', () => {
    const list = turns(
      view({
        messages: [
          message({ id: 'x', from: 'ai', run: 'r1' }),
          message({ id: 'y', from: 'ai', run: 'r1', at: 4 }),
        ],
        runs: [run()],
        steps: [step()],
      }),
    );
    expect(list.map((t) => t.steps.length)).toEqual([0, 1]);
  });
});
