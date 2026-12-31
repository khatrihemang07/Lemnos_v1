// What was sent to the Mac and not yet confirmed. Each keeps the number it was first asked
// under, so that asking again, also after a restart, never runs it twice: the Mac answers a
// number it has run with what it answered then.
import { ApiError } from '../../lib/client/client';
import type { Acts, Client } from './contract';

export type Kind = 'send' | 'carryOn' | 'giveTo';
export type Kept = {
  request: string;
  name: Kind;
  input: Partial<Acts['send']['input']>;
  at: number;
};
export type Entry = Kept & { state: 'sending' | 'unconfirmed' };

const KEY = 'lemnos.outbox';
/** The Mac keeps what it answered for seven days; after that a number would run again. */
const FORGOTTEN = 6 * 86_400_000;
const STALE = 'This was not confirmed for days. Check the chat before sending it again.';

const code = (e: unknown) => (e instanceof ApiError ? e.code : null);
const words = (e: unknown) => (e instanceof Error ? e.message : String(e));
const number = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) =>
    b.toString(16).padStart(2, '0'),
  ).join('');
const same = (a: Kept, name: Kind, input: Kept['input']) =>
  a.name === name && a.input.chat === input.chat && a.input.text === input.text;

export class Outbox {
  list = $state<Entry[]>([]);
  /** One that was asked again has been taken. */
  onsent: (entry: Entry, answer: unknown) => void = () => {};
  /** The Mac will not take it: what was typed goes back. */
  onrefused: (entry: Entry, why: string) => void = () => {};
  #flying = new Set<string>();

  /** `saves` is false in a browser, where `memory` alone holds them. */
  constructor(
    private client: Pick<Client, 'act'>,
    private saves: boolean,
    private memory: { list?: Kept[] } = {},
  ) {
    let kept: Kept[] = memory.list ?? [];
    if (saves)
      try {
        kept = JSON.parse(localStorage.getItem(KEY) ?? '[]');
      } catch {
        kept = [];
      }
    // Whether an earlier page's asking arrived is not known.
    this.list = kept.map((k) => ({ ...k, state: 'unconfirmed' }));
  }

  /**
   * Asks under a new number. Not done while the outcome is unknown; throws where it is known
   * that nothing happened.
   */
  async send(
    name: Kind,
    input: Kept['input'],
  ): Promise<{ done: true; answer: unknown } | { done: false }> {
    if (this.list.some((e) => same(e, name, input))) return { done: false };
    const entry: Entry = { request: number(), name, input, at: Date.now(), state: 'sending' };
    this.list.push(entry);
    this.#put();
    try {
      return { done: true, answer: await this.#ask(entry) };
    } catch (error) {
      if (code(error) === 'unconfirmed') {
        this.#set(entry.request, 'unconfirmed');
        return { done: false };
      }
      // Never left this device, or refused.
      this.#drop(entry.request);
      throw error;
    }
  }

  /** Asks again, under the same numbers, for all that is not on its way. */
  async replay(): Promise<void> {
    for (const entry of [...this.list]) {
      if (this.#flying.has(entry.request)) continue;
      if (Date.now() - entry.at > FORGOTTEN) {
        this.#drop(entry.request);
        this.onrefused(entry, STALE);
        continue;
      }
      this.#set(entry.request, 'sending');
      try {
        const answer = await this.#ask(entry);
        this.onsent(entry, answer);
      } catch (error) {
        const known = code(error);
        // Not reached, or lost again: it may have arrived the first time.
        if (known === null || known === 'unreachable' || known === 'unconfirmed')
          this.#set(entry.request, 'unconfirmed');
        else {
          this.#drop(entry.request);
          if (known !== 'not_paired') this.onrefused(entry, words(error));
        }
      }
    }
  }

  clear(): void {
    this.list = [];
    this.#put();
  }

  async #ask(entry: Entry): Promise<unknown> {
    this.#flying.add(entry.request);
    try {
      const answer = await this.client.act(entry.name, entry.input as never, entry.request);
      this.#drop(entry.request);
      return answer;
    } finally {
      this.#flying.delete(entry.request);
    }
  }

  #set(request: string, state: Entry['state']): void {
    const entry = this.list.find((e) => e.request === request);
    if (entry) entry.state = state;
  }
  #drop(request: string): void {
    this.list = this.list.filter((e) => e.request !== request);
    this.#put();
  }
  #put(): void {
    const kept: Kept[] = this.list.map(({ state: _, ...k }) => ({ ...k, input: { ...k.input } }));
    this.memory.list = kept;
    if (!this.saves) return;
    try {
      localStorage.setItem(KEY, JSON.stringify(kept));
    } catch {
      // Then it is kept only while the app is open.
    }
  }
}
