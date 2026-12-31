// Where the user is and what is open. Every screen acts through this, so the Mac and the phone
// do the same things.

import { getContext, setContext } from 'svelte';
import type { CoreSettings } from '../settings/engine';
import { busy, chatItems, taker } from './actions';
import {
  type Acts,
  type ChatRow,
  type Client,
  keeps,
  type MenuItem,
  type Profile,
} from './contract';
import { haptic } from './host';
import { choices, lastModel } from './models';
import { asSent } from './skills';
import { Store } from './store.svelte';
import { HARNESS, profileName } from './words';

export type Place = 'home' | 'chat' | 'activity' | 'analysis' | 'settings';
export const PLACES: [Place, string][] = [
  ['home', 'Home'],
  ['chat', 'Chat'],
  ['activity', 'Activity'],
  ['analysis', 'Analysis'],
  ['settings', 'Settings'],
];

type Choice = { profile: string; model: string };
export type Menu = { items: MenuItem[]; x: number; y: number; title: string };
export type Ask = {
  title: string;
  confirm: string;
  value?: string;
  text?: string;
  danger?: boolean;
  /** Whether it still needs asking: once it does not, the question goes by itself. */
  still?(): boolean;
  run(value: string): void;
};
export type Toast = { text: string; undo?: () => void };

/** The choices the frame follows, and what only the session can do. */
export type Prefs = {
  readonly settings: Pick<
    CoreSettings,
    'theme' | 'navigation' | 'askBeforeStop' | 'openFirst' | 'textSize'
  >;
  set(patch: Partial<CoreSettings>): Promise<void>;
  /** Asks the Mac again. */
  retry?(): Promise<void>;
  /** A phone with its own samples is offered a Mac. */
  connect?: () => void;
  /** Something the session wants said, once. */
  readonly notice?: { text: string; long: boolean } | null;
};
export type Picker = { where: 'home' | 'chat'; row: number; anchor: DOMRect };

const get = (key: string) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};
const put = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value);
  } catch {
    // The choice then only lasts until a restart.
  }
};

export class Shell {
  store: Store;
  place = $state<Place>('home');
  /** The open chat; null is a new one. */
  openId = $state<string | null>(null);
  /** The selected row on Home. */
  sel = $state<string | null>(null);
  chosen = $state<Record<string, Choice>>({});
  folder = $state('~/Lemnos');
  /** The folder of a chat begun from Home's line. */
  homeFolder = $state('~/Lemnos');
  /** The skill picked for a box, by that box. */
  picked: Record<string, string> = $state({});
  nolist = $state(false);
  /** The phone's new chat page. */
  composing = $state(false);
  /** The section Settings opens on, when something led there. */
  section = $state<'ai' | undefined>();
  /** Where the phone's open chat goes back to. */
  from: Place = 'chat';
  nodid = $state(get('lemnos-nodid') === '1');
  menu = $state<Menu | null>(null);
  ask = $state<Ask | null>(null);
  toast = $state<Toast | null>(null);
  palette = $state(false);
  picker = $state<Picker | null>(null);
  /** Closes the open skill list. */
  skills = $state<(() => void) | null>(null);
  /** The run whose steps are shown in the column or a sheet. */
  did = $state<string | null>(null);
  didSheet = $state(false);
  archive = $state(false);
  /** Questions this device has answered. */
  answered = new Set<string>();
  /** What is chosen and written for a question not yet answered, by chat and question. */
  asking = new Map<string, { picks: string[][]; words: string[] }>();
  wide = $state(false);
  #toast: ReturnType<typeof setTimeout> | undefined;

  constructor(
    client: Client,
    public phone: boolean,
    readonly prefs: Prefs,
  ) {
    this.store = new Store(client);
    this.store.outbox.onsent = (entry, answer) => {
      haptic('done');
      this.say('Sent.');
      if (entry.name === 'send' && !entry.input.chat) void this.#began(answer as string);
    };
    this.store.ongone = () =>
      this.say('That chat was deleted. Your words are in a new chat.', undefined, true);
    this.store.onunsaved = this.store.outbox.onunsaved = () =>
      this.say(
        'This device cannot save what you type: it is lost if Lemnos closes before it is sent.',
        undefined,
        true,
      );
    this.store.outbox.onrefused = (entry, why) => {
      const { chat, text } = entry.input;
      if (text && chat && !this.store.row(chat)) return this.store.adrift(chat, text);
      if (entry.input.text) {
        const key = entry.input.chat ?? 'new';
        this.#back('chat', key, entry.input.text);
        this.store.unsent[key] = `Not sent. ${why}`;
      }
      this.say(`Not sent. ${why}`, undefined, true);
    };
  }

  /** Home's line, kept over a quit like a chat's draft. */
  get find(): string {
    return this.store.drafts.home ?? '';
  }
  set find(text: string) {
    this.store.draft('home', text);
  }

  get nav(): 'dock' | 'rail' {
    return this.prefs.settings.navigation;
  }

  /** The window has become small, or large again: the same places, laid out the other way. */
  relayout(phone: boolean): void {
    if (phone === this.phone) return;
    this.phone = phone;
    this.menu = this.picker = null;
    this.wide = false;
    const draft = this.store.drafts.new ?? '';
    if (phone) {
      this.palette = false;
      // Home's line is the phone's new chat page.
      if (this.place === 'home' && this.find.trim()) {
        this.store.draft('new', draft ? `${this.find}\n${draft}` : this.find);
        this.find = '';
        this.openId = null;
        this.from = 'home';
        this.place = 'chat';
        this.composing = true;
      } else if (this.place === 'chat' && !this.openId) {
        this.from = 'chat';
        this.composing = !!draft;
      } else if (this.place !== 'chat') this.openId = null;
    } else if (this.composing) {
      this.composing = false;
      this.openId = null;
      // And back into the line, where the words fit one.
      if (this.from === 'home' && !draft.includes('\n')) {
        this.find = draft;
        this.store.draft('new', '');
        this.place = 'home';
      }
    }
  }

  /** A browser keeps Command and a number for its tabs, so Option is offered there. */
  get goKey(): string {
    return this.store.device.kind === 'browser' ? '⌥' : '⌘';
  }

  get away(): boolean {
    return this.store.device.away;
  }

  get chat(): ChatRow | undefined {
    return this.store.row(this.openId);
  }

  go(place: Place, section?: 'ai'): void {
    this.close();
    this.section = section;
    this.composing = false;
    // The phone's Chat tab is the list; its chats open over it.
    if (this.phone) this.openId = null;
    if (place === 'chat' && this.openId && !this.chat) this.openId = null;
    this.place = place;
    if (place === 'chat' && !this.phone && this.openId) this.#seen(this.openId);
  }

  open(id: string): void {
    this.close();
    if (!(this.phone && this.place === 'chat' && this.openId)) this.from = this.place;
    this.composing = false;
    this.openId = id;
    this.sel = id;
    this.did = null;
    this.place = 'chat';
    void this.store.watch(id);
    this.#seen(id);
  }

  /** The chat of a tapped notice, from anywhere; Home alone for `''`. Back then leads home. */
  openByNotice(id: string): void {
    this.go('home');
    if (id) this.open(id);
  }

  /** A new chat. */
  fresh(): void {
    this.close();
    if (this.phone) {
      this.from = this.place;
      this.composing = true;
      // Home's line leads here, so who was chosen beside it comes along.
      const home = this.chosen.home;
      if (this.place === 'home' && home) this.chosen.new = { ...home };
    }
    this.folder = this.phone && this.place === 'home' ? this.homeFolder : '~/Lemnos';
    this.openId = null;
    this.did = null;
    this.place = 'chat';
  }

  #seen(id: string): void {
    if (this.store.row(id)?.unread && !this.away) void this.run('read', { chat: id, on: true });
  }

  close(): void {
    this.menu = this.ask = this.picker = null;
    this.palette = this.didSheet = false;
  }

  say(text: string, undo?: () => void, long = false): void {
    this.toast = { text, undo };
    clearTimeout(this.#toast);
    this.#toast = setTimeout(
      () => {
        this.toast = null;
      },
      long ? 35_000 : undo ? 5000 : 2500,
    );
  }

  /** An act whose failure is told to the user. False when refused, or not yet confirmed. */
  async run<N extends keyof Acts>(name: N, input: Acts[N]['input']): Promise<boolean> {
    try {
      if (name === 'carryOn' || name === 'giveTo')
        return (await this.store.send(name, input as never)).done;
      await this.store.act(name, input);
      return true;
    } catch (e) {
      this.say(e instanceof Error ? e.message : String(e));
      return false;
    }
  }

  get defaultProfile(): Profile | undefined {
    return this.store.profiles.find((p) => p.isDefault) ?? this.store.profiles[0];
  }

  /** Who answers next: in Home's line, or in the open (or new) chat. */
  who(where: 'home' | 'chat'): { id: string; name: string; model: string } {
    const key = where === 'home' ? 'home' : (this.openId ?? 'new');
    const chat = where === 'chat' ? this.chat : undefined;
    const choice = this.chosen[key];
    const id = choice?.profile ?? chat?.profile ?? this.defaultProfile?.id ?? '';
    const profile = this.store.profiles.find((p) => p.id === id);
    return {
      id,
      name: profileName(this.store.profiles, id, chat?.harness),
      // Nothing chosen is the tool's own default; a new chat takes what was last used.
      model: choice?.model ?? (chat ? (chat.chosen ?? '') : lastModel(profile, this.store.rows)),
    };
  }

  /** Whether the AI that would answer in the open chat has been removed. */
  get gone(): boolean {
    const { profiles, profilesRead } = this.store;
    return !!this.chat && profilesRead && !profiles.some((p) => p.id === this.who('chat').id);
  }

  /** Who a chat is offered to; where its own AI was removed, one of the same harness will do. */
  heir(row: ChatRow): Profile | undefined {
    const kept = this.store.profiles.some((p) => p.id === row.profile);
    return taker(row, this.store.profiles) ?? (kept ? undefined : this.defaultProfile);
  }

  choose(key: string, profile: string, model: string): void {
    this.chosen[key] = { profile, model };
  }

  /**
   * Sends from Home's line (which begins a chat) or from a chat's box. The words leave the box at
   * once and come back only where it is known that nothing was sent. Answers the chat's id.
   */
  async send(where: 'home' | 'chat', raw: string): Promise<string | undefined> {
    const text = raw.trim();
    if (!text) return;
    // The box the words are in, under which anything said of them goes.
    const box = where === 'home' ? 'home' : (this.openId ?? 'new');
    delete this.store.unsent[box];
    if (this.away || navigator.onLine === false) {
      this.store.unsent[box] = 'Not sent. Your Mac cannot be reached.';
      return;
    }
    if (where === 'chat' && this.gone) {
      this.store.unsent[box] = 'Not sent. Its AI was removed.';
      return;
    }
    const chat = where === 'chat' ? (this.openId ?? undefined) : undefined;
    const who = this.who(where);
    const folder = chat ? undefined : where === 'home' ? this.homeFolder : this.folder;
    const key = chat ?? 'new';
    const picked = this.picked[box];
    if (where === 'chat') this.store.draft(key, '');
    else {
      this.find = '';
      this.sel = null;
    }
    delete this.picked[box];
    let sent: Awaited<ReturnType<Store['send']>>;
    try {
      let words: { text: string; skill?: string } = { text };
      if (text.startsWith('/') && who.id) {
        const at = chat ? this.store.row(chat)?.folder : folder;
        const has = await this.store.knownSkills(who.id, at);
        // Not known in time: a picked one goes as picked, the rest as typed.
        words = has ? asSent(text, has, picked) : { text, skill: picked };
      }
      sent = await this.store.send('send', {
        chat,
        ...words,
        profile: who.id || undefined,
        model: who.model || undefined,
        folder,
      });
    } catch (e) {
      this.#back(where, key, raw);
      if (picked) this.picked[box] = picked;
      this.store.unsent[box] = `Not sent. ${e instanceof Error ? e.message : String(e)}`;
      // It may have been refused because the chat has gone: then the words move on.
      void this.store.refresh();
      return;
    }
    if (!sent.done) return;
    const id = sent.answer as string;
    haptic('done');
    if (where === 'home') {
      this.homeFolder = '~/Lemnos';
      this.say(`Sent to ${who.name}`);
    } else if (!chat) await this.#began(id);
    return id;
  }

  /** The words go back to where they were typed, before anything typed since. */
  #back(where: 'home' | 'chat', key: string, text: string): void {
    const join = (now: string) => (now ? `${text}\n${now}` : text);
    if (where === 'home') this.find = join(this.find);
    else this.store.draft(key, join(this.store.drafts[key] ?? ''));
  }

  /** An example goes into the new chat's box, after anything already typed there. */
  example(text: string): void {
    const now = this.store.drafts.new;
    this.store.draft('new', now ? `${now}\n${text}` : text);
  }

  /** A browser keeps nothing over a reload or a closed tab, so it is to ask before either. */
  get unsaved(): boolean {
    if (keeps(this.store.device)) return false;
    const { drafts, outbox } = this.store;
    return !!(Object.keys(drafts).length || outbox.list.length);
  }

  /** A first message has made its chat: it is opened where the new one is on screen. */
  async #began(id: string): Promise<void> {
    delete this.chosen.new;
    if (this.openId || this.place !== 'chat') return;
    this.composing = false;
    this.openId = id;
    this.sel = id;
    await this.store.watch(id);
  }

  async give(id: string): Promise<void> {
    const row = this.store.row(id);
    const to = row && this.heir(row);
    if (!to) return;
    delete this.chosen[id];
    if (await this.run('giveTo', { chat: id, profile: to.id })) this.say(`${to.name} has it now.`);
  }

  stop(id: string): void {
    this.#sure(
      'Stop this chat?',
      'What was done so far is kept.',
      'Stop',
      async () => {
        if (!(await this.run('stop', { chat: id }))) return;
        haptic('done');
        this.say('Stopped. What was done is kept.');
      },
      () => {
        const row = this.store.row(id);
        return !!row && busy(row);
      },
    );
  }

  stopAll(): void {
    this.#sure('Stop everything?', 'Every chat that is working or waiting stops.', 'Stop all', () =>
      this.run('stopAll', {}),
    );
  }

  /** Asks first, where the user wants to be asked before stopping. */
  #sure(
    title: string,
    text: string,
    confirm: string,
    run: () => unknown,
    still?: () => boolean,
  ): void {
    if (!this.prefs.settings.askBeforeStop) void run();
    else this.ask = { title, text, confirm, still, run: () => void run() };
  }

  /** What the quiet "Open" means, with the way to close it. */
  openInfo(row: ChatRow): void {
    const name = HARNESS[row.harness];
    this.ask = {
      title: `${name} is open`,
      text: `${name} stays open for 10 minutes. Close it to free memory.`,
      confirm: `Close ${name}`,
      still: () => !!this.store.row(row.id)?.open,
      run: () => void this.closeTool(row.id),
    };
  }

  async closeTool(id: string): Promise<void> {
    if (await this.run('close', { chat: id })) this.say('Closed.');
  }

  /** Ends what a stopped chat's AI left running: it goes with its tool, which the next message opens again. */
  async endLeft(id: string): Promise<void> {
    if (await this.run('close', { chat: id })) this.say('Ended.');
  }

  wait(id: string): void {
    const row = this.store.row(id);
    if (row?.state === 'waiting') void this.run('cancelWait', { chat: id });
    else if (row?.state === 'limited' && row.resetsAt) void this.run('wait', { chat: id });
  }

  copy(text: string, said = 'Copied'): void {
    navigator.clipboard?.writeText(text).then(
      () => this.say(said),
      () => this.say('Could not copy'),
    );
  }

  async toTerminal(chat: string): Promise<void> {
    try {
      const line = await this.store.client.query('terminalCommand', { chat });
      this.copy(line, 'Copied. Paste it in your terminal.');
    } catch (e) {
      this.say(e instanceof Error ? e.message : String(e));
    }
  }

  items(row: ChatRow, shown = this.place === 'chat' && this.openId === row.id): MenuItem[] {
    return chatItems(
      row,
      { away: this.away, profiles: this.store.profiles, shown },
      {
        open: (id) => this.open(id),
        full: this.phone
          ? undefined
          : (id) => {
              this.nolist = true;
              this.open(id);
            },
        act: async (name, input) => {
          if (name === 'stop') return this.stop((input as Acts['stop']['input']).chat);
          if (name === 'close') return this.closeTool((input as Acts['close']['input']).chat);
          if (!(await this.run(name, input))) return;
          if (name === 'archive') {
            if (this.phone) haptic('done');
            const { chat, on } = input as Acts['archive']['input'];
            if (on && this.openId === chat) this.openId = null;
            if (this.sel === chat) this.sel = null;
            this.say(
              on ? 'Archived' : 'Unarchived',
              () => void this.run('archive', { chat, on: !on }),
            );
          } else if (name === 'giveTo') {
            const { chat, profile } = input as Acts['giveTo']['input'];
            delete this.chosen[chat];
            const harness = this.store.row(chat)?.harness ?? row.harness;
            const to = profileName(this.store.profiles, profile, harness);
            this.say(`${to} has it now.`);
          }
        },
        rename: (c) => {
          this.ask = {
            title: 'Rename chat',
            confirm: 'Rename',
            value: c.title,
            run: (title) => void this.run('rename', { chat: c.id, title }),
          };
        },
        copy: (text) => this.copy(text),
        terminal:
          !this.phone && this.store.device.kind === 'mac'
            ? (c) => void this.toTerminal(c.id)
            : undefined,
        remove: (c) => {
          this.ask = {
            title: 'Delete this chat?',
            text: `"${c.title}" and everything in it goes for good.`,
            confirm: 'Delete',
            danger: true,
            run: async () => {
              if (this.openId === c.id) this.openId = null;
              // What stands in its box goes with it, as asked; it is back if this is refused.
              const typed = this.store.drafts[c.id] ?? '';
              this.store.draft(c.id, '');
              if (!(await this.run('delete', { chat: c.id }))) this.store.draft(c.id, typed);
            },
          };
        },
      },
    );
  }

  /** A context menu: the system's on the Mac app, the drawn one in a browser, a sheet on a phone. */
  show(items: MenuItem[], x: number, y: number, title = ''): void {
    if (!this.phone && this.store.client.contextMenu)
      this.store.client.contextMenu(items, { x, y });
    else this.menu = { items, x, y, title };
  }

  /** Choosing the AI and its model: beside the line on the Mac, a sheet on a phone. */
  pickProfile(where: 'home' | 'chat', anchor: Element): void {
    this.picker = this.picker ? null : { where, row: -1, anchor: anchor.getBoundingClientRect() };
  }

  profileItems(where: 'home' | 'chat'): MenuItem[] {
    const now = this.who(where);
    const key = where === 'home' ? 'home' : (this.openId ?? 'new');
    return this.store.profiles.map((p) => ({
      label: p.name,
      check: p.id === now.id,
      sub: choices(p).map(({ id: model, name, full }) => ({
        label: model ? (full ?? name) : `${name}, ${full}`,
        check: p.id === now.id && model === now.model,
        run: () => this.choose(key, p.id, model),
      })),
    }));
  }

  folderItems(where: 'home' | 'chat' = 'chat'): MenuItem[] {
    const now = where === 'home' ? this.homeFolder : this.folder;
    const set = (folder: string) => {
      if (where === 'home') this.homeFolder = folder;
      else this.folder = folder;
    };
    // One chosen with the dialog stands in the list though no chat has used it yet.
    // The first is Lemnos's own, which the engine spells out whole.
    const known = this.store.folders.map((f) =>
      /^\/Users\/[^/]+\/Lemnos$/.test(f) ? '~/Lemnos' : f,
    );
    const all = [...new Set([...known, now])];
    return [
      ...all.map((f) => ({ label: f, check: f === now, run: () => set(f) })),
      '-',
      {
        label: 'Choose a folder…',
        run: () => {
          const pick = this.store.client.pickFolder;
          if (pick)
            void pick.call(this.store.client).then((f) => {
              if (f) set(f);
            });
          else
            this.ask = {
              title: 'Work folder on your Mac',
              confirm: 'Use this folder',
              value: now,
              run: (f) => set(f.trim() || now),
            };
        },
      },
    ];
  }

  toggleList(): void {
    if (this.place === 'chat' && !this.phone) this.nolist = !this.nolist;
  }
  /** What it did: a column beside a wide window's chat, else a panel over it. */
  toggleDid(): void {
    if (this.phone || !this.chat) return;
    // Closed and opened again, it shows the latest run.
    if (this.wide ? !this.nodid : this.didSheet) this.did = null;
    if (!this.wide) {
      this.didSheet = !this.didSheet;
      return;
    }
    this.nodid = !this.nodid;
    if (keeps(this.store.device)) put('lemnos-nodid', this.nodid ? '1' : '');
  }
  theme(): 'dark' | 'light' {
    return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark';
  }
  toggleTheme(): void {
    void this.prefs
      .set({ theme: this.theme() === 'dark' ? 'light' : 'dark' })
      .catch((e) => this.say(e instanceof Error ? e.message : String(e)));
  }

  /* ---------- back ---------- */

  get canGoBack(): boolean {
    return (
      this.place !== 'home' ||
      !!(
        this.skills ||
        this.menu ||
        this.ask ||
        this.picker ||
        this.palette ||
        this.didSheet ||
        this.composing
      )
    );
  }

  /**
   * The system's Back: closes what is on top, then goes Home. False means there is nothing left
   * to close and the app may be left.
   */
  handleBack(): boolean {
    if (this.ask) this.ask = null;
    else if (this.menu) this.menu = null;
    else if (this.picker) this.picker = null;
    else if (this.skills) this.skills();
    else if (this.palette) this.palette = false;
    else if (this.didSheet) this.didSheet = false;
    else if (backInside()) return true;
    else if (this.composing || (this.phone && this.place === 'chat' && this.openId)) {
      this.composing = false;
      this.openId = null;
      this.place = this.from;
    } else if (this.place !== 'home') this.go('home');
    else return false;
    return true;
  }
}

/** A screen's own layer: its sheet or menu takes Escape, an inner page has its Back button. */
function backInside(): boolean {
  const layer = document.querySelector<HTMLElement>('.module [role=dialog], .module [role=menu]');
  if (layer) {
    const at = layer.contains(document.activeElement) ? document.activeElement! : layer;
    at.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    return true;
  }
  const back = document.querySelector<HTMLElement>('.module [data-k="back"]');
  back?.click();
  return !!back;
}

const KEY = Symbol('shell');
export const provideShell = (shell: Shell) => setContext(KEY, shell);
export const useShell = () => getContext<Shell>(KEY);
