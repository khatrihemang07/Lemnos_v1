/** What the engine holds for the test module Errands, invented. */
import { type Done, missing } from './fake-post';

export type FakeErrands = {
  /** What applications cost; null where it cannot be read. */
  costs?: { sent: number; sentUsd: number } | null;
};

export function fakeErrands(options: FakeErrands = {}) {
  let paused = false;
  let waiting: string | null = null;
  return {
    query(name: string, input: unknown) {
      if (name === 'list') return { paused, asked: input };
      if (name === 'profile') return { facts: 3, waiting };
      if (options.costs === null) throw missing('Costs cannot be read.');
      return options.costs ?? { sent: 0, sentUsd: 0 };
    },
    act(name: string): Done {
      if (name === 'pause' || name === 'resume') paused = name === 'pause';
      if (name === 'import') waiting = 'A profile to read through';
      return { message: 'Done.', token: name, undo: null };
    },
  };
}
