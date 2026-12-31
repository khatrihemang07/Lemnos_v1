import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** The device the interface is running on, which need not be the engine. */
export type DeviceInfo = {
  platform: 'macos' | 'android' | 'web';
  name: string;
  /** `none`: not connected to anything. */
  role: 'engine' | 'companion' | 'samples' | 'none';
  engineName: string | null;
  removed: boolean;
  canPair: boolean;
  /** When a companion last heard from its engine, in Unix milliseconds. */
  heardAt?: number | null;
};

/**
 * `contract`: the module's for `module_query`, the engine's for everything else. `current`:
 * whether the engine still holds what it held when this was read, absent where it does not say.
 */
export type Saved<T = unknown> = { value: T; at: number; contract: string; current?: boolean };

export type PairControls = {
  scan(): Promise<DeviceInfo>;
  code(address: string | null, code: string): Promise<DeviceInfo>;
  leave(): Promise<DeviceInfo>;
};

/** Where this device's notices stand. `on` is its own choice. */
export type NoticeStatus = {
  on: boolean;
  permission: 'granted' | 'denied' | 'prompt' | 'unavailable';
  /** The system holds Lemnos back in the background. */
  restricted: boolean;
  /** The system leaves Lemnos out of battery optimisation. Always so on a Mac. */
  exempt: boolean;
  /** How long the phone was last found to have paused Lemnos while it was to listen. */
  pausedSeconds?: number;
  /** When that was found, in Unix milliseconds. */
  pausedAt?: number;
};

/** Notices, which only the Mac and phone apps have. */
export type Notices = {
  /** With `on`, sets whether this device is to tell; turning it on asks for permission. */
  status(on?: boolean): Promise<NoticeStatus>;
  /** The chat now on the screen, or none. */
  shown(chat: string | null): void;
  /** The chat of a notice that was clicked or tapped, once. */
  opened(): Promise<string | null>;
  /** The system's page where notices are allowed, or with `background`, running behind. */
  openSettings(background: boolean): Promise<void>;
  /** Opens Android's own question whether Lemnos may run in the background: on a tap only. */
  askExemption(): Promise<void>;
  /** The chat is `''` where the one of the notice is not there. */
  onOpen(listener: (chat: string) => void): () => void;
  /** The status may have changed: read it again. */
  onChanged(listener: () => void): () => void;
};

/** What macOS lets Lemnos reach, and so every AI it runs. */
export type MacAccess = { fullDisk: boolean; accessibility: boolean; screenRecording: boolean };

/** Only the app on a Mac can answer. Looking never makes macOS ask. */
export type Access = {
  status(): Promise<MacAccess>;
  /** That list in System Settings: on a tap only. */
  open(place: keyof MacAccess): Promise<void>;
  /** It may have changed: read it again. */
  onChanged(listener: () => void): () => void;
};

/**
 * What may be stale: the modules named, or everything where `null`.
 */
export type OnChange = (modules: string[] | null) => void;

export type Transport = {
  send(method: string, params: unknown): Promise<unknown>;
  subscribe(onChange: OnChange): () => void;
  device(): Promise<DeviceInfo>;
  saved?(method: string, params: unknown): Promise<Saved | null>;
  pair?: PairControls;
  onChecking?(listener: () => void): () => void;
  onSilence?(listener: () => void): () => void;
  pairError?(): string | null;
  notices?: Notices;
  access?: Access;
  /** True inside the native app, which alone can offer the menu bar icon and opening at login. */
  host?: boolean;
  /** Tells the app that the first frame is painted, so it can show its window. */
  shown?(): void;
};

/** An event of the native app, as a subscription. */
function on<T>(event: string, run: (payload: T) => void): () => void {
  const unlisten = listen<T>(event, (heard) => run(heard.payload));
  return () => void unlisten.then((stop) => stop());
}

const tauriNotices: Notices = {
  status: (on) => invoke('notices', on === undefined ? {} : { on }),
  shown: (chat) => void invoke('chat_shown', { chat }),
  opened: () => invoke('opened_by_notice'),
  openSettings: (background) => invoke('open_notice_settings', { background }),
  askExemption: () => invoke('ask_notice_exemption'),
  onOpen: (listener) => on<string>('open-chat', listener),
  onChanged(listener) {
    const stop = on('notices-changed', listener);
    // The person may have changed it in the system's settings meanwhile.
    window.addEventListener('focus', listener);
    return () => {
      window.removeEventListener('focus', listener);
      stop();
    };
  },
};

const tauriAccess: Access = {
  status: () => invoke('mac_access'),
  open: (place) => invoke('open_access_settings', { place }),
  onChanged(listener) {
    window.addEventListener('focus', listener);
    return () => window.removeEventListener('focus', listener);
  },
};

export function tauriTransport(): Transport {
  return {
    host: true,
    notices: tauriNotices,
    access: tauriAccess,
    shown: () => void invoke('ready'),
    send: (method, params) => invoke('call', { method, params }),
    device: () => invoke('device'),
    saved: (method, params) => invoke('saved', { method, params }),
    pair: {
      scan: () => invoke('pair_scan'),
      code: (address, code) => invoke('pair_code', { address, code }),
      leave: () => invoke('pair_leave'),
    },
    onChecking: (listener) => on('checking', listener),
    subscribe(onChange) {
      const all = () => onChange(null);
      const stop = [
        on<{ modules?: string[] | null } | null>('engine-changed', (said) =>
          onChange(said?.modules ?? null),
        ),
        on('device-changed', all),
      ];
      window.addEventListener('focus', all);
      return () => {
        window.removeEventListener('focus', all);
        for (const s of stop) s();
      };
    },
  };
}

type Fetcher = (input: string, init: RequestInit) => Promise<Response>;

/** For the sandbox dev server, which has no events: refresh when the window is focused. */
export function httpTransport(fetcher: Fetcher = (input, init) => fetch(input, init)): Transport {
  return {
    // The dev server is the engine of the Mac it runs on, seen from a browser there.
    device: async () => ({
      platform: 'macos',
      name: 'This Mac',
      role: 'engine',
      engineName: null,
      removed: false,
      canPair: false,
    }),
    async send(method, params) {
      const response = await fetcher('/call', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ method, params }),
      });
      const text = await response.text();
      if (response.ok) return JSON.parse(text);
      // A body that is not an engine error (a proxy failure, say) fails to parse or has no code.
      throw JSON.parse(text);
    },
    subscribe(onChange) {
      const all = () => onChange(null);
      window.addEventListener('focus', all);
      return () => window.removeEventListener('focus', all);
    },
  };
}
