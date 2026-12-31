// The device and its engine: what it is, whether the Mac answers, pairing, and the settings.
// Every screen that is not about chats is chosen from here.

import { CONTRACT, type EngineInfo, type ModuleInfo } from '../../lib/client/bindings';
import { ApiError, type Client as Link } from '../../lib/client/client';
import { DEFAULT_SETTINGS } from '../../lib/client/defaults';
import type { DeviceInfo, Saved } from '../../lib/client/transport';
import { CONTRACT as CHAT } from '../../modules/chat/types';
import type { CoreSettings, Engine } from '../settings/engine';
import { forget } from './carry';
import { type Device, NOT_SAVED } from './contract';
import { EngineClient, type Native, type Standing } from './engine';
import { applyLook } from './look';
import { updateLine } from './outdated';
import { forgetDrafts } from './store.svelte';
import { onSeen, unseen } from './unseen';

/** What stands where the app would, or `app` itself. */
export type Phase = 'loading' | 'connect' | 'noengine' | 'outdated' | 'error' | 'app';

/** How often a visible page asks again while the engine does not answer. */
const RECHECK = 5000;
/** The dev server says nothing of changes, so a browser on it asks. */
const POLL = 1500;
const CHECKING = 'The connection dropped. Checking with your Mac.';
/** Settings a companion changes by itself, without the Mac. */
const OWN_LOOK = new Set(['theme', 'textSize', 'reduceMotion']);

const DEFAULTS: CoreSettings = DEFAULT_SETTINGS;

const UNKNOWN: DeviceInfo = {
  platform: 'web',
  name: '',
  role: 'engine',
  engineName: null,
  removed: false,
  canPair: false,
};

const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class Session implements Standing {
  info = $state.raw<DeviceInfo>(UNKNOWN);
  engineInfo = $state.raw<EngineInfo | null>(null);
  settings = $state.raw<CoreSettings>(DEFAULTS);
  phase = $state<Phase>('loading');
  error = $state('');
  away = $state(false);
  asking = $state(false);
  /** A phone with its own samples is being asked to connect to a Mac. */
  connecting = $state(false);
  pairFailed = $state('');
  /** Grows when the device changes what it is, so that nothing of before stays on screen. */
  epoch = $state(0);
  lastRead = $state(0);
  notice = $state<{ text: string; long: boolean } | null>(null);
  /** Removal erased words that had not reached the Mac. */
  erasedUnsent = $state(false);
  #chat = $state.raw<ModuleInfo | null>(null);

  readonly client: EngineClient;
  readonly engine: Engine;
  #refreshing: Promise<void> | null = null;
  #again = false;

  constructor(
    readonly link: Link,
    readonly host = false,
    native: Native = {},
  ) {
    this.client = new EngineClient(link, this, native);
    this.engine = {
      call: async (method, params) => {
        const patch = (params as { patch?: object } | null)?.patch;
        // The look of a device that is not the engine is its own.
        const own =
          this.info.role !== 'engine' &&
          !!patch &&
          Object.keys(patch).every((k) => OWN_LOOK.has(k));
        const no = READS.has(method) || own ? null : this.refusal();
        if (no) throw new Error(no);
        // Once the Mac is known to be away it is not waited for: a read ends at once, in what
        // this device holds or in saying that it holds nothing.
        if (READS.has(method) && this.away && this.companion()) {
          if (method === 'settings_get') return this.settings as never;
          if (method === 'engine_info' && this.engineInfo) return this.engineInfo as never;
          throw new ApiError('unreachable', NOT_SAVED);
        }
        try {
          return (await link.call(method as never, params as never)) as never;
        } catch (error) {
          if (!(error instanceof ApiError) || error.code !== 'unreachable') throw error;
          if (method === 'settings_get') return this.settings as never;
          throw error;
        }
      },
    };
  }

  /* ---------- how it stands with the engine ---------- */

  companion(): boolean {
    return this.info.role === 'companion';
  }
  get engineName(): string {
    return this.info.engineName ?? this.engineInfo?.deviceName ?? 'your Mac';
  }
  get noun(): string {
    return this.info.platform === 'android' ? 'phone' : 'device';
  }
  /** A module this device does not understand: its saved copy is read only. */
  get locked(): boolean {
    return this.companion() && !!this.#chat && this.#chat.contract !== CHAT;
  }
  device(): Device {
    return {
      kind: this.info.platform === 'android' ? 'android' : this.host ? 'mac' : 'browser',
      away: this.away || this.asking,
      checking: this.asking,
      companion: this.companion(),
      savedAt: this.away || this.asking ? this.lastRead : undefined,
    };
  }
  savedFirst(): boolean {
    // Once the Mac is known to be away it is not tried at every question: the session asks it.
    return this.asking || this.locked || (this.away && this.companion());
  }
  /** The age said is that of the newest thing shown. */
  saw(at: number): void {
    if ((this.away || this.asking) && at > this.lastRead) this.lastRead = at;
  }
  refusal(): string | null {
    if (this.locked) return this.updateLine('Chat');
    if (this.asking) return 'Still checking with your Mac. Try again in a moment.';
    if (this.away)
      return this.companion()
        ? 'Changes are off until your Mac answers.'
        : 'Changes are off until the engine answers.';
    return null;
  }
  updateLine(what: string): string {
    return updateLine(this.engineInfo?.version ?? __VERSION__, __VERSION__, this.noun, what);
  }
  lost(): void {
    if (this.away) return;
    this.away = true;
    this.client.changed();
  }
  reached(): void {
    this.lastRead = Date.now();
    if (!this.away) return;
    this.away = false;
    this.client.changed();
  }
  unpaired(): void {
    void this.refresh();
  }

  /* ---------- reading ---------- */

  start(): () => void {
    void this.refresh();
    const stops = [
      this.link.subscribe((modules) => {
        if (unseen()) return;
        if (!modules || !this.away) void this.refresh();
        this.client.changed(modules);
      }),
      this.link.onChecking(() => {
        this.notice = { text: CHECKING, long: true };
      }),
      // Silence means not answering, until a read says otherwise.
      this.link.onSilence(() => {
        if (unseen()) return;
        if (this.engineInfo) this.lost();
        void this.refresh();
      }),
    ];
    const dev = !this.host;
    let timers: ReturnType<typeof setInterval>[] = [];
    // Nothing is asked again and again for a page that cannot be seen.
    const clocks = () => {
      for (const t of timers) clearInterval(t);
      timers = [];
      if (unseen()) return;
      timers = [
        setInterval(() => {
          if (this.away || this.phase === 'error')
            void this.refresh().then(() => this.client.changed());
        }, RECHECK),
        setInterval(() => {
          if (dev && this.info.role === 'engine' && this.phase === 'app' && !this.away)
            this.client.changed();
        }, POLL),
      ];
    };
    clocks();
    // Shown again: read once what changed meanwhile, which was not listened to.
    const seen = onSeen((hidden) => {
      clocks();
      if (!hidden) void this.refresh().then(() => this.client.changed());
    });
    // With no network at all there is no point in waiting for silence.
    const offline = () => {
      if (unseen() || !this.companion() || this.phase !== 'app') return;
      this.lost();
      // Also learns when the Mac was last heard from.
      void this.refresh();
    };
    const online = () => void (unseen() || this.refresh());
    window.addEventListener('offline', offline);
    window.addEventListener('online', online);
    const scheme = window.matchMedia?.('(prefers-color-scheme: dark)');
    const look = () => applyLook(this.settings);
    scheme?.addEventListener?.('change', look);
    return () => {
      for (const stop of stops) stop();
      for (const t of timers) clearInterval(t);
      seen();
      window.removeEventListener('offline', offline);
      window.removeEventListener('online', online);
      scheme?.removeEventListener?.('change', look);
    };
  }

  /** One reading at a time; a request made meanwhile is answered by one more. */
  refresh(): Promise<void> {
    if (this.#refreshing) {
      this.#again = true;
      return this.#refreshing;
    }
    this.#refreshing = (async () => {
      do {
        this.#again = false;
        await this.#read();
      } while (this.#again);
      this.#refreshing = null;
    })();
    return this.#refreshing;
  }

  retry(): Promise<void> {
    if (this.phase === 'error') this.phase = 'loading';
    return this.refresh().then(() => this.client.changed());
  }

  #became(info: DeviceInfo): void {
    const before = this.phase === 'loading' ? null : this.info.role;
    this.info = info;
    // Also on a page just loaded: a browser may have been removed while it was closed.
    if (info.removed) this.#erase();
    if (before === null || before === info.role) return;
    if (info.role !== 'companion' && info.role !== 'none') return;
    // Nothing read from where it was before belongs to where it is now.
    this.engineInfo = null;
    this.#chat = null;
    this.away = this.asking = this.connecting = false;
    forget();
    this.epoch += 1;
    this.phase = 'loading';
    if (info.role === 'companion')
      this.notice = { text: `Connected to ${this.engineName}.`, long: false };
  }

  #erase(): void {
    if (forgetDrafts(this.client)) this.erasedUnsent = true;
    forget();
    try {
      const drafts = localStorage.getItem('lemnos-drafts') ?? '{}';
      const open = localStorage.getItem('lemnos.outbox') ?? sessionStorage.getItem('lemnos.outbox');
      if (drafts !== '{}' || open) this.erasedUnsent = true;
      localStorage.removeItem('lemnos-drafts');
      localStorage.removeItem('lemnos.outbox');
      sessionStorage.removeItem('lemnos.outbox');
    } catch {
      // Nothing could have been kept either.
    }
  }

  #take(settings: unknown): void {
    this.settings = { ...DEFAULTS, ...(settings as Partial<CoreSettings>) };
    applyLook(this.settings);
  }

  async #read(again = false): Promise<void> {
    try {
      const info = await this.link.device();
      // While the Mac was heard from, what had been read was still so.
      if (info.role === 'companion' && info.heardAt)
        this.lastRead = Math.max(this.lastRead, info.heardAt);
      this.pairFailed = this.link.pairError() ?? this.pairFailed;
      this.#became(info);
      if (info.role === 'none' || this.connecting) {
        this.#take(await this.link.call('settings_get', null).catch(() => this.settings));
        this.phase = info.canPair || this.connecting ? 'connect' : 'noengine';
        return;
      }
      if (this.phase !== 'app' && this.companion()) await this.#showSaved();
      const engine = await this.link.call('engine_info', null);
      this.engineInfo = engine;
      if (this.companion() && engine.contract !== CONTRACT) {
        this.#take(await this.link.call('settings_get', null).catch(() => this.settings));
        this.asking = false;
        this.phase = 'outdated';
        return;
      }
      if (engine.status.state === 'no_engine') {
        this.phase = 'noengine';
        return;
      }
      const [modules, settings] = await Promise.all([
        this.link.call('modules_list', null),
        this.link.call('settings_get', null),
      ]);
      this.#chat = modules.find((m) => m.id === 'chat') ?? null;
      this.#take(settings);
      const was = this.away || this.asking;
      this.away = this.asking = false;
      this.lastRead = Date.now();
      this.error = '';
      this.phase = 'app';
      if (was) this.client.changed();
    } catch (error) {
      // The device has just learnt it is not paired: ask it what it is now.
      if (!again && error instanceof ApiError && error.code === 'not_paired')
        return this.#read(true);
      if (this.phase === 'app') {
        const was = this.away;
        this.asking = false;
        this.away = true;
        if (!was) this.client.changed();
      } else {
        this.error = words(error);
        this.phase = 'error';
      }
    }
  }

  /** A phone opens on what it last saw, while the Mac is asked. */
  async #showSaved(): Promise<void> {
    const [engine, modules, settings] = await Promise.all([
      this.link.saved('engine_info', null),
      this.link.saved('modules_list', null),
      this.link.saved('settings_get', null),
    ]);
    const fits = (c: Saved | null): c is Saved => !!c && c.contract === CONTRACT;
    if (!fits(engine) || !fits(modules) || !fits(settings)) return;
    this.engineInfo = engine.value as EngineInfo;
    this.#chat = (modules.value as ModuleInfo[]).find((m) => m.id === 'chat') ?? null;
    this.#take(settings.value);
    this.lastRead = Math.min(engine.at, modules.at, settings.at);
    this.asking = true;
    this.phase = 'app';
  }

  /* ---------- changing ---------- */

  /** Settings showed a choice the engine has taken. */
  took(settings: CoreSettings): void {
    this.settings = settings;
    applyLook(settings);
  }

  /** Shown at once, saved through the engine, and put back if that fails. */
  async set(patch: Partial<CoreSettings>): Promise<void> {
    const before = this.settings;
    const own = this.info.role !== 'engine' && Object.keys(patch).every((k) => OWN_LOOK.has(k));
    const no = own ? null : this.refusal();
    if (no) throw new Error(no);
    this.took({ ...before, ...patch });
    try {
      const saved = await this.link.call('settings_set', { patch: patch as never });
      if (!own) this.#take(saved);
    } catch (error) {
      if (own) return;
      this.took(before);
      throw error;
    }
  }

  /* ---------- pairing ---------- */

  async pair(connect: () => Promise<unknown>): Promise<void> {
    await connect();
    this.erasedUnsent = false;
    this.connecting = false;
    this.pairFailed = '';
    this.phase = 'loading';
    await this.refresh();
  }
}

/** Settings' calls that change nothing. */
const READS = new Set([
  'engine_info',
  'settings_get',
  'ai_view',
  'devices_list',
  'storage_info',
  'activity_page',
]);
