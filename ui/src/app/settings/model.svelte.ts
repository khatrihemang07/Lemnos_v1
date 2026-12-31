import type { NoticeStatus } from '../../lib/client/transport';
import type { Client, Profile } from '../lib/contract';
import type { AiView, CoreSettings, DevicesView, Engine, EngineInfo, StorageInfo } from './engine';

export type Toast = (text: string, undo?: () => void) => void;

/** What the engine holds, as far as Settings has read it, and the changes to it. */
export class Model {
  settings = $state.raw<CoreSettings | null>(null);
  ai = $state.raw<AiView | null>(null);
  devices = $state.raw<DevicesView | null>(null);
  info = $state.raw<EngineInfo | null>(null);
  storage = $state.raw<StorageInfo | null>(null);
  profiles = $state.raw<Profile[]>([]);
  failed = $state(false);
  /** This device's notices; stays null where there are none. */
  notices = $state.raw<NoticeStatus | null>(null);
  /** The read under way, so that an older one ending late says nothing. */
  #asked = 0;

  constructor(
    readonly engine: Engine,
    readonly client: Client,
    readonly toast: Toast,
    readonly onsettings: (s: CoreSettings) => void,
  ) {}

  /** With `on`, sets this device's own choice. */
  async setNotices(on?: boolean) {
    const controls = this.client.notices;
    if (!controls) return;
    await this.attempt(async () => {
      this.notices = await controls.status(on);
    });
  }

  async load() {
    void this.setNotices();
    const mine = ++this.#asked;
    const read = async <T>(run: () => Promise<T>, take: (v: T) => void) => {
      try {
        const value = await run();
        if (mine === this.#asked) take(value);
        return true;
      } catch {
        return false;
      }
    };
    const results = await Promise.all([
      read(
        () => this.engine.call('settings_get', null),
        (v) => (this.settings = v),
      ),
      read(
        () => this.engine.call('ai_view', null),
        (v) => (this.ai = v),
      ),
      read(
        () => this.engine.call('devices_list', null),
        (v) => (this.devices = v),
      ),
      read(
        () => this.engine.call('engine_info', null),
        (v) => (this.info = v),
      ),
      read(
        () => this.client.profiles(),
        (v) => (this.profiles = v),
      ),
    ]);
    if (mine !== this.#asked) return;
    this.failed = results.includes(false);
    // What is stored is one section's detail: without it the rest still stands.
    await read(
      () => this.engine.call('storage_info', null),
      (v) => (this.storage = v),
    );
  }

  /** Runs a change and says why when the engine refuses. */
  async attempt(run: () => Promise<void>): Promise<boolean> {
    try {
      await run();
      return true;
    } catch (error) {
      this.toast(error instanceof Error ? error.message : 'Could not do that');
      return false;
    }
  }

  /** Shown at once; put back if the engine refuses. */
  async set(patch: Partial<CoreSettings>) {
    const before = this.settings;
    if (!before) return;
    this.settings = { ...before, ...patch };
    this.onsettings(this.settings);
    const ok = await this.attempt(async () => {
      this.settings = await this.engine.call('settings_set', { patch });
    });
    if (!ok) {
      this.settings = before;
      this.onsettings(before);
    }
  }
}
