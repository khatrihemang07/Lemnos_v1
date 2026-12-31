import { describe, expect, it } from 'vitest';
import { earlier, liveStep, merge, turns } from './conversation';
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

describe('long chats', () => {
  it('takes the answer’s own rev, not a step’s', () => {
    const next = merge(view({ rev: 4 }), view({ rev: 6, steps: [step({ rev: 90 })], more: true }));
    expect(next.rev).toBe(6);
  });
  it('adds an earlier page without moving rev or losing messages', () => {
    const held = view({
      rev: 9,
      older: true,
      messages: [message()],
      steps: [step({ id: 'late', began: 20 })],
    });
    const next = earlier(
      held,
      view({ rev: 0, older: false, steps: [step({ id: 'early', began: 5 })] }),
      'steps',
    );
    expect(next.rev).toBe(9);
    expect(next.older).toBe(false);
    expect(next.steps.map((s) => s.id)).toEqual(['early', 'late']);
    expect(next.messages).toHaveLength(1);
  });
  it('adds earlier messages in front and leaves what is known of the steps', () => {
    const held = view({
      rev: 9,
      older: true,
      olderMessages: true,
      messages: [message({ id: 'm2' })],
    });
    const next = earlier(held, view({ rev: 0, messages: [message({ id: 'm1' })] }), 'messages');
    expect(next.messages.map((m) => m.id)).toEqual(['m1', 'm2']);
    expect(next).toMatchObject({ older: true, olderMessages: false, rev: 9 });
  });
  it('keeps knowing there is nothing earlier after a newer part', () => {
    expect(merge(view({ older: false }), view({ rev: 3, older: true }), true).older).toBe(false);
    expect(merge(view({ older: true }), view({ rev: 3, older: false })).older).toBe(true);
  });
});

describe('a whole reading after a long run', () => {
  const held = view({ steps: [step({ id: 's1', began: 1 }), step({ id: 's2', began: 2 })] });
  it('replaces the held steps when it does not reach them, so the middle can be read', () => {
    const next = view({
      rev: 9,
      older: true,
      steps: [step({ id: 's301', began: 301 }), step({ id: 's302', began: 302 })],
    });
    const now = merge(held, next, true);
    expect(now.steps.map((s) => s.id)).toEqual(['s301', 's302']);
    expect(now.older).toBe(true);
  });
  it('does the same for messages', () => {
    const had = view({ messages: [message({ id: 'm1' })] });
    const next = view({ rev: 9, olderMessages: true, messages: [message({ id: 'm301' })] });
    const now = merge(had, next, true);
    expect(now.messages.map((m) => m.id)).toEqual(['m301']);
    expect(now.olderMessages).toBe(true);
  });
  it('keeps them when the two overlap', () => {
    const next = view({ rev: 9, older: true, steps: [step({ id: 's2', began: 2 })] });
    const now = merge(held, next, true);
    expect(now.steps.map((s) => s.id)).toEqual(['s1', 's2']);
    expect(now.older).toBe(false);
  });
});

describe('the live line', () => {
  it('names the working step that began first, and how many work with it', () => {
    const steps = [
      step({ id: 'done', began: 1 }),
      step({ id: 'write', began: 6, state: 'working', label: 'Write notes.md' }),
      step({ id: 'sleep', began: 5, state: 'working', label: 'Run sleep 20' }),
    ].sort((a, b) => a.began - b.began);
    expect(liveStep(steps)).toMatchObject({
      step: { id: 'sleep' },
      label: 'Run sleep 20, and 1 more',
    });
    expect(liveStep(steps.slice(0, 2))?.label).toBe('Run sleep 20');
    expect(liveStep([step()])).toBeUndefined();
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

describe('a message sent in mid-work', () => {
  const working = run({ id: 'r1', began: 10, outcome: 'working', steps: 2 });
  const steps = [step({ id: 's1', began: 11 }), step({ id: 's2', began: 30 })];
  const first = message({ id: 'm1', at: 9, run: 'r1', state: 'done' });
  const mid = message({ id: 'm2', at: 20, run: 'r1' });
  const drawn = (messages: ReturnType<typeof message>[], runs = [working], all = steps) =>
    turns(view({ messages, runs, steps: all })).map(
      (t) => `${t.message?.id ?? ''}[${t.steps.map((s) => s.id)}]`,
    );

  it('stands after the steps so far, and the later ones follow it', () => {
    expect(drawn([first, mid])).toEqual(['m1[]', '[s1]', 'm2[]', '[s2]']);
    expect(drawn([first, mid], [working], [steps[0]!])).toEqual(['m1[]', '[s1]', 'm2[]', '[]']);
  });
  it('goes to the end when the tool did not take it, and stays there', () => {
    const waiting = { ...mid, run: undefined };
    const answer = message({ id: 'a1', at: 25, from: 'ai', run: 'r1', state: 'writing' });
    expect(drawn([first, waiting, answer])).toEqual(['m1[]', 'a1[s1,s2]', 'm2[]']);
    const done = run({ id: 'r1', began: 10, ended: 40 });
    const next = run({ id: 'r2', began: 41, outcome: 'working' });
    const taken = { ...mid, run: 'r2' };
    expect(drawn([first, taken, answer], [done, next])).toEqual([
      'm1[]',
      'a1[s1,s2]',
      'm2[]',
      '[]',
    ]);
  });
});
