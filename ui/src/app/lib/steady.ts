// A working chat's status holds still: the last step's words stay until the next step begins,
// and change at most every few seconds, always ending on the newest.
import type { ChatRow } from './contract';

export const HOLD = 3000;

type Held = {
  run?: number;
  shown: string;
  newest: string;
  at: number;
  timer?: ReturnType<typeof setTimeout>;
};

export class Steady {
  #held = new Map<string, Held>();

  /** `later` is told the words of a chat that had to wait for them. */
  constructor(readonly later: (chat: string, step: string) => void) {}

  row(row: ChatRow): ChatRow {
    let held = this.#held.get(row.id);
    // Every other state, and a new run, starts afresh and shows at once.
    if (row.state !== 'working' || (held && held.run !== row.began)) {
      clearTimeout(held?.timer);
      this.#held.delete(row.id);
      held = undefined;
      if (row.state !== 'working') return row;
    }
    if (!held) {
      if (!row.step) return row;
      this.#held.set(row.id, { run: row.began, shown: row.step, newest: row.step, at: Date.now() });
      return row;
    }
    held.newest = row.step || held.newest;
    this.#turn(row.id, held);
    return { ...row, step: held.shown };
  }

  #turn(id: string, held: Held): void {
    if (held.timer !== undefined || held.newest === held.shown) return;
    const wait = held.at + HOLD - Date.now();
    if (wait <= 0) {
      held.shown = held.newest;
      held.at = Date.now();
      return;
    }
    held.timer = setTimeout(() => {
      held.timer = undefined;
      if (held.newest === held.shown) return;
      this.#turn(id, held);
      this.later(id, held.shown);
    }, wait);
  }

  stop(): void {
    for (const held of this.#held.values()) clearTimeout(held.timer);
    this.#held.clear();
  }
}
