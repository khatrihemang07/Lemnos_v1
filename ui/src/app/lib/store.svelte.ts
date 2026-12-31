// What the screens know of the engine. It asks again after each change, and for a chat it
// already holds it asks only for what is newer than its `rev`.
import type { Acts, ChatRow, ChatView, Client, Device, Profile } from './contract';
import { merge } from './conversation';

const DRAFTS = 'lemnos-drafts';
const read = (): Record<string, string> => {
  try {
    return JSON.parse(localStorage.getItem(DRAFTS) || '{}');
  } catch {
    return {};
  }
};
const words = (e: unknown): string => (e instanceof Error ? e.message : String(e));

export class Store {
  rows = $state<ChatRow[]>([]);
  archived = $state<ChatRow[]>([]);
  views = $state<Record<string, ChatView>>({});
  profiles = $state<Profile[]>([]);
  folders = $state<string[]>([]);
  drafts = $state<Record<string, string>>(read());
  device = $state<Device>({ kind: 'mac', away: false });
  now = $state(Date.now());
  loaded = $state(false);
  /** Why the chats could not be read; '' when they could. */
  error = $state('');

  #watched: string[] = [];
  #running: Promise<void> | undefined;
  #again = false;

  constructor(readonly client: Client) {
    this.device = client.device();
  }

  /** Returns the way to stop. */
  start(): Promise<void> & { stop: () => void } {
    const off = this.client.onChange(() => void this.refresh());
    const timer = setInterval(() => {
      this.now = Date.now();
    }, 1000);
    return Object.assign(this.refresh(), {
      stop: () => {
        off();
        clearInterval(timer);
      },
    });
  }

  /** Keeps a chat's view up to date; the last few stay held. */
  watch(id: string): Promise<void> {
    this.#watched = [id, ...this.#watched.filter((x) => x !== id)].slice(0, 4);
    return this.refresh();
  }

  refresh(): Promise<void> {
    if (this.#running) {
      this.#again = true;
      return this.#running;
    }
    this.#running = (async () => {
      do {
        this.#again = false;
        await this.#load();
      } while (this.#again);
      this.#running = undefined;
    })();
    return this.#running;
  }

  idle(): Promise<void> {
    return this.#running ?? Promise.resolve();
  }

  async #load(): Promise<void> {
    const { client } = this;
    this.device = client.device();
    this.now = Date.now();
    try {
      const [rows, archived, profiles, folders] = await Promise.all([
        client.query('list', {}),
        client.query('list', { archived: true }),
        client.profiles(),
        client.query('folders', {}),
      ]);
      this.rows = rows.filter((r) => !r.archived);
      this.archived = archived.filter((r) => r.archived);
      this.profiles = profiles;
      this.folders = folders;
      for (const id of [...this.#watched]) {
        if (![...rows, ...archived].some((r) => r.id === id)) {
          delete this.views[id];
          this.#watched = this.#watched.filter((x) => x !== id);
          continue;
        }
        const held = this.views[id];
        const next = await client.query('chat', held ? { id, after: held.rev } : { id });
        this.views[id] = held ? merge(held, next) : next;
      }
      this.error = '';
    } catch (e) {
      this.error = words(e);
    }
    this.loaded = true;
  }

  async act<N extends keyof Acts>(name: N, input: Acts[N]['input']): Promise<Acts[N]['answer']> {
    const answer = await this.client.act(name, input);
    await this.refresh();
    return answer;
  }

  row(id: string | null | undefined): ChatRow | undefined {
    return id
      ? (this.rows.find((r) => r.id === id) ?? this.archived.find((r) => r.id === id))
      : undefined;
  }

  draft(key: string, text: string): void {
    if (text) this.drafts[key] = text;
    else delete this.drafts[key];
    try {
      localStorage.setItem(DRAFTS, JSON.stringify(this.drafts));
    } catch {
      // A full or closed store only loses the draft after a restart.
    }
  }
}
