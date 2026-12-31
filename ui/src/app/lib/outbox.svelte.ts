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
/** `waiting`: the same was sent again, and goes once the one before it is settled. */
export type Entry = Kept & { state: 'sending' | 'waiting' | 'unconfirmed' | 'sent' };

const KEY = 'lemnos.outbox';
/** The same again within this is the same tap, felt twice. */
const REPEAT = 1000;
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
  a.name === name &&
  Object.keys({ ...a.input, ...input }).every(
    (k) => a.input[k as keyof Kept['input']] === input[k as keyof Kept['input']],
  );

export class Outbox {
  list = $state<Entry[]>([]);
  /** What the Mac has taken whose chat has not been read since. Held only while open. */
  sent = $state<Entry[]>([]);
  /** One that was asked again has been taken. */
  onsent: (entry: Entry, answer: unknown) => void = () => {};
  /** The Mac will not take it: what was typed goes back. */
  onrefused: (entry: Entry, why: string) => void = () => {};
  /** What is open could not be saved: it is lost if the app closes before it is confirmed. */
  onunsaved: () => void = () => {};
  #flying = new Set<string>();

  /**
   * `store` is the phone's own, and in a browser the tab's: that lives over a reload and is
   * gone with the tab.
   */
  constructor(
    private client: Pick<Client, 'act'>,
    private store: Storage,
  ) {
    let kept: Kept[] = [];
    try {
      kept = JSON.parse(store.getItem(KEY) ?? '[]');
    } catch {
      // Nothing kept that can be read.
    }
    // Whether an earlier page's asking arrived is not known.
    this.list = kept.map((k, i) => ({
      ...k,
      state: kept.slice(0, i).some((e) => same(e, k.name, k.input)) ? 'waiting' : 'unconfirmed',
    }));
  }

  /**
   * Asks under a new number. A Carry on or Give it to that is still open is not asked again;
   * the same message is, once the first is settled. Not done while the outcome is unknown, or
   * while it waits; throws where it is known that nothing happened.
   */
  async send(
    name: Kind,
    input: Kept['input'],
  ): Promise<{ done: true; answer: unknown } | { done: false }> {
    const twin = [...this.list].reverse().find((e) => same(e, name, input));
    if (twin && (name !== 'send' || Date.now() - twin.at < REPEAT)) return { done: false };
    const state = twin ? 'waiting' : 'sending';
    const entry: Entry = { request: number(), name, input, at: Date.now(), state };
    this.list.push(entry);
    if (!this.#put()) this.onunsaved();
    if (twin) return { done: false };
    try {
      const answer = await this.#ask(entry);
      this.#next();
      return { done: true, answer };
    } catch (error) {
      if (code(error) === 'unconfirmed') {
        this.#set(entry.request, 'unconfirmed');
        return { done: false };
      }
      // Never left this device, or refused.
      this.#drop(entry.request);
      this.#next();
      throw error;
    }
  }

  /** Asks again, under the same numbers, for all that is not on its way or behind another. */
  async replay(): Promise<void> {
    const asked = new Set<string>();
    for (;;) {
      // Looked for anew each time: another asking may have settled some meanwhile.
      const entry = this.list.find(
        (e, i) =>
          !asked.has(e.request) &&
          !this.#flying.has(e.request) &&
          !this.list.slice(0, i).some((before) => same(before, e.name, e.input)),
      );
      if (!entry) return;
      asked.add(entry.request);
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
        // This device was removed: what it keeps is erased, and that is said there.
        else if (known === 'not_paired') {
          this.#set(entry.request, 'unconfirmed');
          return;
        } else {
          this.#drop(entry.request);
          this.onrefused(entry, words(error));
        }
      }
    }
  }

  /** One that waited behind another may go now. */
  #next(): void {
    if (this.list.some((e) => e.state === 'waiting')) void this.replay();
  }

  /** Their chat has been read, so the chat shows them. */
  seen(entries: Entry[]): void {
    if (entries.length)
      this.sent = this.sent.filter((e) => !entries.some((x) => x.request === e.request));
  }

  clear(): void {
    this.sent = [];
    this.list = [];
    this.#put();
  }

  async #ask(entry: Entry): Promise<unknown> {
    this.#flying.add(entry.request);
    try {
      const answer = await this.client.act(entry.name, entry.input as never, entry.request);
      // Only `send` answers with a chat, the one it has just begun included.
      const chat = entry.name === 'send' ? (answer as string) : entry.input.chat;
      this.sent.push({ ...entry, input: { ...entry.input, chat }, state: 'sent' });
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
  /** False where the device would not take it. */
  #put(): boolean {
    const kept: Kept[] = this.list.map(({ state: _, ...k }) => ({ ...k, input: { ...k.input } }));
    try {
      if (kept.length) this.store.setItem(KEY, JSON.stringify(kept));
      else this.store.removeItem(KEY);
      return true;
    } catch {
      // Then it is kept only while the app is open.
      return false;
    }
  }
}
