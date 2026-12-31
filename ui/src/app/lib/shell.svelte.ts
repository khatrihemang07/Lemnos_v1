// Where the user is and what is open. Every screen acts through this, so the Mac and the phone
// do the same things.
import { getContext, setContext } from 'svelte';
import { chatItems, taker } from './actions';
import { Back } from './back';
import type { Acts, ChatRow, Client, MenuItem, Profile } from './contract';
import { Store } from './store.svelte';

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
  run(value: string): void;
};
export type Toast = { text: string; undo?: () => void };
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
  back: Back;
  place = $state<Place>('home');
  /** The open chat; null is a new one. */
  openId = $state<string | null>(null);
  /** The selected row on Home. */
  sel = $state<string | null>(null);
  find = $state('');
  chosen = $state<Record<string, Choice>>({});
  folder = $state('~/Lemnos');
  nolist = $state(false);
  /** The phone's new chat page. */
  composing = $state(false);
  /** Where the phone's open chat goes back to. */
  from: Place = 'chat';
  nodid = $state(get('lemnos-nodid') === '1');
  nav = $state<'dock' | 'rail'>(get('lemnos-nav') === 'rail' ? 'rail' : 'dock');
  menu = $state<Menu | null>(null);
  ask = $state<Ask | null>(null);
  toast = $state<Toast | null>(null);
  palette = $state(false);
  picker = $state<Picker | null>(null);
  /** The run whose steps are shown in the column or a sheet. */
  did = $state<string | null>(null);
  didSheet = $state(false);
  archive = $state(false);
  wide = $state(false);
  #toast: ReturnType<typeof setTimeout> | undefined;

  constructor(
    client: Client,
    readonly phone: boolean,
    back?: Back,
  ) {
    this.store = new Store(client);
    this.back = back ?? new Back();
  }

  get away(): boolean {
    return this.store.device.away;
  }

  get chat(): ChatRow | undefined {
    return this.store.row(this.openId);
  }

  go(place: Place): void {
    this.close();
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

  /** A new chat. */
  fresh(): void {
    this.close();
    if (this.phone) {
      this.from = this.place;
      this.composing = true;
    }
    this.openId = null;
    this.did = null;
    this.folder = '~/Lemnos';
    this.place = 'chat';
  }

  #seen(id: string): void {
    if (this.store.row(id)?.unread && !this.away) void this.run('read', { chat: id, on: true });
  }

  close(): void {
    this.menu = this.ask = this.picker = null;
    this.palette = this.didSheet = false;
  }

  say(text: string, undo?: () => void): void {
    this.toast = { text, undo };
    clearTimeout(this.#toast);
    this.#toast = setTimeout(
      () => {
        this.toast = null;
      },
      undo ? 5000 : 2500,
    );
  }

  /** An act whose failure is told to the user. Answers undefined when refused. */
  async run<N extends keyof Acts>(
    name: N,
    input: Acts[N]['input'],
  ): Promise<Acts[N]['answer'] | undefined> {
    try {
      return await this.store.act(name, input);
    } catch (e) {
      this.say(e instanceof Error ? e.message : String(e));
      return undefined;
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
      name: profile?.name ?? id,
      model: choice?.model ?? chat?.model ?? profile?.models[0] ?? '',
    };
  }

  choose(key: string, profile: string, model: string): void {
    this.chosen[key] = { profile, model };
  }

  /** Sends from Home's line (which begins a chat) or from the open chat's box. */
  async send(where: 'home' | 'chat', raw: string): Promise<string | undefined> {
    const text = raw.trim();
    if (!text) return;
    if (this.away) {
      this.say('Your Mac is away');
      return;
    }
    const chat = where === 'chat' ? (this.openId ?? undefined) : undefined;
    const who = this.who(where);
    const folder = where === 'chat' && !chat ? this.folder : undefined;
    const id = await this.run('send', {
      chat,
      text,
      profile: who.id || undefined,
      model: who.model || undefined,
      folder,
    });
    if (!id) return;
    if (where === 'home') this.say(`Sent to ${who.name}`);
    else if (!chat) {
      delete this.chosen.new;
      this.composing = false;
      this.openId = id;
      this.sel = id;
      await this.store.watch(id);
    }
    return id;
  }

  async give(id: string): Promise<void> {
    const row = this.store.row(id);
    const to = row && taker(row, this.store.profiles);
    if (!to) return;
    const model = to.models[0];
    delete this.chosen[id];
    await this.run('giveTo', { chat: id, profile: to.id, model });
    this.say(`${to.name} has it now.`);
  }

  async stop(id: string): Promise<void> {
    await this.run('stop', { chat: id });
    this.say('Stopped. What was done is kept.');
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
          await this.run(name, input);
          if (name === 'archive') {
            const { chat, on } = input as Acts['archive']['input'];
            if (on && this.openId === chat) this.openId = null;
            if (this.sel === chat) this.sel = null;
            this.say(
              on ? 'Archived' : 'Unarchived',
              () => void this.run('archive', { chat, on: !on }),
            );
          } else if (name === 'stop') this.say('Stopped. What was done is kept.');
          else if (name === 'giveTo') {
            const { chat, profile } = input as Acts['giveTo']['input'];
            delete this.chosen[chat];
            const to = this.store.profiles.find((p) => p.id === profile)?.name ?? profile;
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
        remove: (c) => {
          this.ask = {
            title: 'Delete this chat?',
            text: `"${c.title}" and everything in it goes for good.`,
            confirm: 'Delete',
            danger: true,
            run: () => {
              if (this.openId === c.id) this.openId = null;
              void this.run('delete', { chat: c.id });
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

  /** Choosing the AI: the list beside the line on the Mac, a sheet on a phone. */
  pickProfile(where: 'home' | 'chat', anchor: Element): void {
    if (this.phone) {
      this.menu = { items: this.profileItems(where), x: 0, y: 0, title: 'Profile and model' };
    } else
      this.picker = this.picker ? null : { where, row: -1, anchor: anchor.getBoundingClientRect() };
  }

  profileItems(where: 'home' | 'chat'): MenuItem[] {
    const now = this.who(where);
    const key = where === 'home' ? 'home' : (this.openId ?? 'new');
    return this.store.profiles.map((p) => ({
      label: p.name,
      check: p.id === now.id,
      sub: p.models.map((model) => ({
        label: model,
        check: p.id === now.id && model === now.model,
        run: () => this.choose(key, p.id, model),
      })),
    }));
  }

  folderItems(): MenuItem[] {
    const set = (folder: string) => {
      this.folder = folder;
    };
    return [
      ...this.store.folders.map((f) => ({ label: f, check: f === this.folder, run: () => set(f) })),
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
              value: this.folder,
              run: (f) => set(f.trim() || this.folder),
            };
        },
      },
    ];
  }

  toggleList(): void {
    if (this.place === 'chat' && !this.phone) this.nolist = !this.nolist;
  }
  toggleDid(): void {
    this.nodid = !this.nodid;
    put('lemnos-nodid', this.nodid ? '1' : '');
  }
  setNav(nav: 'dock' | 'rail'): void {
    this.nav = nav;
    put('lemnos-nav', nav);
  }
  theme(): 'dark' | 'light' {
    return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark';
  }
  toggleTheme(): void {
    const next = this.theme() === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = next;
    put('lemnos-theme', next);
  }
}

const KEY = Symbol('shell');
export const provideShell = (shell: Shell) => setContext(KEY, shell);
export const useShell = () => getContext<Shell>(KEY);
