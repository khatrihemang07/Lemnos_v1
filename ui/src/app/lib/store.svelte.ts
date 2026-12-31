// What the screens know of the engine. It asks again after each change, and for a chat it
// already holds it asks only for what is newer than its `rev`.

import { ApiError } from '../../lib/client/client';
import { busy } from './actions';
import {
  type Acts,
  type ChatRow,
  type ChatView,
  type Client,
  type Device,
  keeps,
  type Profile,
  type Skill,
} from './contract';
import { earlier, merge } from './conversation';
import { type Kept, type Kind, Outbox } from './outbox.svelte';
import { Steady } from './steady';
import { onSeen, unseen } from './unseen';

/** How often a phone reads a working chat whole, to have a fresh copy if the Mac goes. */
const WHOLE_EVERY = 20_000;
const DRAFTS = 'lemnos-drafts';
/** The least between two askings of all that is open, so that they never follow on at once. */
const ASK_AGAIN_AFTER = 500;
const read = (): Record<string, string> => {
  try {
    return JSON.parse(localStorage.getItem(DRAFTS) || '{}');
  } catch {
    return {};
  }
};
/** A browser saves nothing of a chat: what is typed there lives as long as the page. */
const inMemory = new WeakMap<object, Record<string, string>>();
const saves = (client: Client) => keeps(client.device());
/** What was typed is not for whoever pairs this browser next. */
export const forgetDrafts = (client: object) => {
  const had = Object.keys(inMemory.get(client) ?? {}).length > 0;
  inMemory.delete(client);
  return had;
};
const words = (e: unknown): string => (e instanceof Error ? e.message : String(e));

export class Store {
  rows = $state<ChatRow[]>([]);
  archived = $state<ChatRow[]>([]);
  views = $state<Record<string, ChatView>>({});
  profiles = $state<Profile[]>([]);
  folders = $state<string[]>([]);
  /** The skills last read, by profile and folder. */
  skills = $state<Record<string, Skill[]>>({});
  /** The list of skills that is open, asked again after a change. */
  #asked: { profile: string; folder?: string } | undefined;
  #steady = new Steady((id, step) => {
    this.rows = this.rows.map((r) => (r.id === id ? { ...r, step } : r));
  });
  /** The profiles have been read, so that none means there is none. */
  profilesRead = $state(false);
  drafts = $state<Record<string, string>>({});
  /** Why the words back in a box were not sent, by that box, until something is typed there. */
  unsent = $state<Record<string, string>>({});
  now = $state(Date.now());
  loaded = $state(false);
  /** Why the chats could not be read; '' when they could. */
  error = $state('');

  #watched: string[] = [];
  /** Moves with each change told, for a client whose device is not itself reactive. */
  #told = $state(0);
  /** The engine has answered, so what is held is newer than any saved copy. */
  #heard = false;
  /** Chats that could not be read, and why. */
  unread = $state<Record<string, string>>({});
  /** When each chat was last read whole. */
  #whole: Record<string, number> = {};
  /** The chats that are or were there, by which one that has gone is known. */
  #known = new Set<string>();
  /** What was typed in a chat that has gone is now in a new chat's box. */
  ongone: () => void = () => {};
  /** What is typed cannot be saved on this device. */
  onunsaved: () => void = () => {};
  #unsaved = false;
  #running: Promise<void> | undefined;
  #again = false;

  /** What was sent from a phone or browser and is not yet confirmed. */
  outbox: Outbox;

  constructor(readonly client: Client) {
    this.drafts = saves(client) ? read() : { ...inMemory.get(client) };
    this.outbox = new Outbox(client, saves(client) ? localStorage : sessionStorage);
    // A box that was kept belongs to a chat that was there.
    for (const key of Object.keys(this.drafts))
      if (key !== 'new' && key !== 'home') this.#known.add(key);
  }

  /** How it stands with the Mac: asked of the session each time, never kept here. */
  get device(): Device {
    void this.#told;
    return this.client.device();
  }

  /**
   * Sends what starts work. A phone or browser keeps it until the Mac has confirmed it: a lost
   * answer is then asked for again, never sent a second time.
   */
  async send<N extends Kind>(
    name: N,
    input: Acts[N]['input'],
  ): Promise<{ done: true; answer: Acts[N]['answer'] } | { done: false }> {
    if (!this.client.device().companion) return { done: true, answer: await this.act(name, input) };
    const result = await this.outbox.send(name, input as Kept['input']);
    const read = this.refresh();
    // A chat that has just begun is opened at once: reading it may take as long as the Mac does.
    if (!(result.done && name === 'send' && !(input as Kept['input']).chat)) await read;
    return result as { done: true; answer: Acts[N]['answer'] } | { done: false };
  }

  /** Returns the way to stop. */
  start(): Promise<void> & { stop: () => void } {
    const off = this.client.onChange(() => {
      this.#told++;
      void this.refresh();
    });
    let timer: ReturnType<typeof setInterval> | undefined;
    // The clock that times what is at work runs only while it can be seen.
    const clock = () => {
      clearInterval(timer);
      if (unseen()) return;
      this.now = this.#time();
      timer = setInterval(() => {
        this.now = this.#time();
      }, 1000);
    };
    clock();
    const seen = onSeen((hidden) => {
      clock();
      // Leaving the app is the moment to keep what a working chat holds.
      if (!hidden || !this.client.device().companion) return;
      this.#whole = {};
      void this.refresh();
    });
    return Object.assign(this.refresh(), {
      stop: () => {
        seen();
        off();
        clearInterval(timer);
        this.#steady.stop();
        clearTimeout(this.#later);
        this.#later = undefined;
      },
    });
  }

  /** Reads what a profile can do in a folder. One that cannot say has none. */
  /** Null while the tool is still being asked what it has. */
  async loadSkills(profile: string, folder?: string): Promise<Skill[] | null> {
    const key = `${profile}\n${folder ?? ''}`;
    this.#asked = { profile, folder };
    try {
      const list = await this.client.query('skills', { profile, folder });
      if (list) this.skills[key] = list;
      return list;
    } catch {
      return this.skills[key] ?? null;
    }
  }

  /** What an AI has, waited for where it is not known yet; null when that takes too long. */
  async knownSkills(profile: string, folder?: string): Promise<Skill[] | null> {
    const key = `${profile}\n${folder ?? ''}`;
    for (let i = 0; i < 20; i++) {
      const list = this.skills[key] ?? (await this.loadSkills(profile, folder));
      if (list) return list;
      await new Promise((r) => setTimeout(r, 400));
    }
    return null;
  }

  closeSkills(): void {
    this.#asked = undefined;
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

  /** While the Mac is away time stands: where it got to here, or where the copy was saved. */
  #time(): number {
    const { away, savedAt } = this.client.device();
    if (!away) return Date.now();
    return this.#heard ? this.now : (savedAt ?? this.now);
  }

  idle(): Promise<void> {
    return this.#running ?? Promise.resolve();
  }

  async #load(): Promise<void> {
    const { client } = this;
    this.now = this.#time();
    try {
      const kept = this.device.away && !this.device.checking && this.#heard;
      const rows = kept ? [...this.rows, ...this.archived] : await this.#lists();
      for (const id of [...this.#watched]) {
        if (![...rows, ...this.archived].some((r) => r.id === id)) {
          delete this.views[id];
          this.#watched = this.#watched.filter((x) => x !== id);
          continue;
        }
        try {
          await this.#view(
            id,
            rows.find((r) => r.id === id),
          );
          delete this.unread[id];
        } catch (e) {
          // One chat that cannot be read leaves the rest as they are.
          this.unread[id] = words(e);
        }
      }
      if (!this.device.away) {
        this.#heard = true;
        // Back with the Mac: ask again for what was not confirmed, under the same numbers.
        if (this.outbox.list.some((e) => e.state === 'unconfirmed')) void this.#replay();
      }
      this.error = '';
    } catch (e) {
      // While the Mac is asked, a copy that cannot be vouched for is not yet anything to say.
      if (client.device().checking) return;
      this.error = words(e);
    }
    this.loaded = true;
  }

  #paging: Record<string, Promise<void> | undefined> = {};

  /** Reads one page of a chat's earlier messages and one of its earlier steps, where there are any. */
  older(id: string): Promise<void> {
    this.#paging[id] ??= (async () => {
      for (const of of ['messages', 'steps'] as const) {
        const view = this.views[id];
        if (!view) return;
        const more = of === 'steps' ? view.older : view.olderMessages;
        const before = more ? view[of][0]?.id : undefined;
        if (!before) continue;
        try {
          const page = await this.client.query('chat', { id, before });
          const held = this.views[id];
          if (held) this.views[id] = earlier(held, page, of);
        } catch {
          // Asked again at the next scroll or opening.
        }
      }
    })().finally(() => {
      this.#paging[id] = undefined;
    });
    return this.#paging[id];
  }

  /** Reads earlier pages until all of a run's steps are held. */
  async fill(id: string, run: string): Promise<void> {
    for (let i = 0; i < 100; i++) {
      const held = this.views[id];
      const wanted = held?.runs.find((r) => r.id === run)?.steps ?? 0;
      if (!held?.older || held.steps.filter((s) => s.run === run).length >= wanted) return;
      const before = held.steps.length;
      await this.older(id);
      if (this.views[id]?.steps.length === before) return;
    }
  }

  /** A step whose words were cut, read whole. */
  async whole(id: string, step: string): Promise<void> {
    try {
      const full = await this.client.query('step', { id: step });
      const held = this.views[id];
      if (held)
        this.views[id] = { ...held, steps: held.steps.map((s) => (s.id === step ? full : s)) };
    } catch {
      // The cut words stay, and say they are cut.
    }
  }

  /** A message that was cut, read whole. */
  async wholeMessage(id: string, message: string): Promise<void> {
    try {
      const full = await this.client.query('message', { id: message });
      const held = this.views[id];
      if (held)
        this.views[id] = {
          ...held,
          messages: held.messages.map((m) => (m.id === message ? full : m)),
        };
    } catch {
      // The cut words stay, and can be asked for again.
    }
  }

  /** The list must be read; the rest keeps what it had where it cannot be. */
  async #lists(): Promise<ChatRow[]> {
    const { client } = this;
    const [list, archived, profiles, folders] = await Promise.allSettled([
      client.query('list', {}),
      client.query('list', { archived: true }),
      client.profiles(),
      client.query('folders', {}),
    ]);
    if (list.status === 'rejected') throw list.reason;
    const rows = list.value;
    const old = archived.status === 'fulfilled' ? archived.value : this.archived;
    this.rows = rows.filter((r) => !r.archived).map((r) => this.#steady.row(r));
    if (this.#asked) void this.loadSkills(this.#asked.profile, this.#asked.folder);
    this.archived = old.filter((r) => r.archived);
    if (profiles.status === 'fulfilled') {
      this.profiles = profiles.value;
      this.profilesRead = true;
    }
    if (folders.status === 'fulfilled') this.folders = folders.value;
    // Only two whole lists from the Mac itself can say that a chat has gone.
    if (archived.status === 'fulfilled' && !this.device.away) await this.#sweep([...rows, ...old]);
    return rows;
  }

  async #sweep(rows: ChatRow[]): Promise<void> {
    const there = new Set(rows.map((r) => r.id));
    for (const id of this.#known) {
      // Kept as known: something may yet be put in its box.
      if (there.has(id) || !this.drafts[id]) continue;
      // The two lists are not one moment: only the chat itself can say that it has gone.
      try {
        await this.client.query('chat', { id });
      } catch (e) {
        const text = this.drafts[id];
        if (text && e instanceof ApiError && e.code === 'not_found') this.adrift(id, text);
      }
    }
    for (const id of there) this.#known.add(id);
  }

  /** A chat that has gone has no box: its words go to a new chat's, after what stands there. */
  adrift(chat: string, text: string): void {
    const now = this.drafts.new;
    this.draft(chat, '');
    this.draft('new', now ? `${now}\n${text}` : text);
    this.unsent.new = 'That chat was deleted. What you typed for it is here.';
    this.ongone();
  }

  async #view(id: string, row: ChatRow | undefined): Promise<void> {
    const { client } = this;
    const held = this.views[id];
    // A phone keeps only whole answers: it reads one whole again once a run has ended, now and
    // then while one goes on, and when the app is left.
    const companion = client.device().companion;
    const stale = Date.now() - (this.#whole[id] ?? 0) >= WHOLE_EVERY;
    const again = companion && !!held && !!row && (busy(row) ? stale : busy(held.chat));
    const after = held && !again ? held.rev : undefined;
    // What was sent before this read is in its answer, where the Mac gave it.
    const sent = this.outbox.sent.filter((e) => e.input.chat === id);
    let next = await client.query('chat', after === undefined ? { id } : { id, after });
    if (after === undefined) this.#whole[id] = Date.now();
    let now = held ? merge(held, next, after === undefined) : next;
    // What did not fit in one answer is asked for at once.
    for (let i = 0; next.more && i < 50; i++) {
      next = await client.query('chat', { id, after: next.rev });
      now = merge(now, next);
    }
    this.views[id] = now;
    if (!client.device().away) this.outbox.seen(sent);
  }

  #replaying = false;
  #askedAt = 0;
  #later: ReturnType<typeof setTimeout> | undefined;
  /**
   * An asking that fails can itself say that something changed, which leads here again: the
   * next one waits, or the app would do nothing else.
   */
  async #replay(): Promise<void> {
    if (this.#replaying || this.#later) return;
    const wait = this.#askedAt + ASK_AGAIN_AFTER - Date.now();
    if (wait > 0) {
      this.#later = setTimeout(() => {
        this.#later = undefined;
        void this.#replay();
      }, wait);
      return;
    }
    this.#replaying = true;
    try {
      await this.outbox.replay();
    } finally {
      this.#replaying = false;
      this.#askedAt = Date.now();
    }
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
    delete this.unsent[key];
    if (text) this.drafts[key] = text;
    else delete this.drafts[key];
    if (!saves(this.client)) {
      inMemory.set(this.client, { ...this.drafts });
      return;
    }
    try {
      localStorage.setItem(DRAFTS, JSON.stringify(this.drafts));
      this.#unsaved = false;
    } catch {
      // A full or closed store loses the draft at a restart: said once, not at every letter.
      if (!this.#unsaved) this.onunsaved();
      this.#unsaved = true;
    }
  }
}
