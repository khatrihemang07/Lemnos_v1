// Everything Settings asks of the engine: AI connections, devices, pairing and settings. The names
// and shapes are those of Talaria's client (`ui/src/lib/client/bindings.ts`), so wiring this up is
// passing a client whose `call` has these methods. What Talaria does not have is marked NEW.

export type Theme = 'system' | 'light' | 'dark';
export type TextSize = 'small' | 'standard' | 'large';

export type CoreSettings = {
  theme: Theme;
  textSize: TextSize;
  openAtLogin: boolean;
  /** NEW fields, all of them below. */
  openFirst: 'home' | 'lastChat';
  askBeforeStop: boolean;
  soundWhenDone: boolean;
  reduceMotion: boolean;
  navigation: 'dock' | 'rail';
  notifyDone: boolean;
  notifyNeeds: boolean;
  notifyFailed: boolean;
  quietHours: boolean;
  quietFrom: string;
  quietTo: string;
  keepActivity: 'forever' | 'year' | 'days90';
};

export type AiTool = 'claude' | 'codex' | 'command_code';
export type AiTarget =
  /** An own address answers only. NEW: `model` may be empty. */
  | { kind: 'endpoint'; address: string; model: string }
  /** NEW: `config_folder`, the other way to name a second Claude account. */
  | {
      kind: 'tool';
      tool: AiTool;
      model: string | null;
      token_file: string | null;
      config_folder?: string | null;
    };
export type AiStatus =
  | { state: 'untested' }
  | { state: 'testing' }
  | { state: 'working' }
  | { state: 'failed'; reason: string };
export type AiConnection = {
  id: string;
  name: string;
  target: AiTarget;
  hasKey: boolean;
  status: AiStatus;
  isDefault: boolean;
  /** NEW: who is signed in, and the models the tool offers. */
  account?: string | null;
  models?: string[];
};
export type AiView = { tools: boolean; connections: AiConnection[] };
export type AiDraft = { id: string | null; name: string; target: AiTarget; key: string | null };

export type DeviceKind = 'android' | 'browser';
export type PairedDevice = {
  id: string;
  name: string;
  kind: DeviceKind;
  connected: boolean;
  lastSeen: string | null;
  current: boolean;
};
export type PairingCode = {
  kind: DeviceKind;
  /** An SVG path, `qrSize` modules square. */
  qr: string;
  qrSize: number;
  address: string;
  code: string;
  secondsLeft: number;
};
export type BrowserAccess = {
  enabled: boolean;
  state:
    | 'off'
    | 'ready'
    | 'not_installed'
    | 'signed_out'
    | 'no_certificates'
    | 'port_in_use'
    | 'failed';
  address: string | null;
};
export type DevicesView = {
  devices: PairedDevice[];
  pairing: PairingCode | null;
  browser: BrowserAccess;
};

export type EngineInfo = { version: string; deviceName: string; dataFolder: string };
export type UndoToken = { module: string; token: string };
export type Outcome = { message: string; undo: UndoToken | null };
/** NEW: what is kept on the Mac, in bytes. */
export type StorageInfo = { chats: number; activity: number; settings: number };

/** One entry of the engine's own Activity: what was done on the app and its devices. */
export type ActivityEntry = {
  id: number;
  /** Absent for Lemnos itself; `chat` for what a chat did. */
  module: string | null;
  title: string;
  detail: string;
  /** Local date and time, such as `2026-12-26T10:20`. */
  at: string;
  device: string;
  state: 'done' | 'failed' | 'unconfirmed' | 'started';
  /** How many times in a row, for repeated failures. */
  count: number;
};
export type ActivityPage = { entries: ActivityEntry[]; next: number | null };

export type EngineApi = {
  activity_page: {
    params: { before?: number; words?: string };
    result: ActivityPage;
  };
  engine_info: { params: null; result: EngineInfo };
  settings_get: { params: null; result: CoreSettings };
  settings_set: { params: { patch: Partial<CoreSettings> }; result: CoreSettings };
  ai_view: { params: null; result: AiView };
  ai_connection_save: { params: { draft: AiDraft }; result: AiView };
  ai_connection_remove: { params: { id: string }; result: Outcome };
  ai_connection_test: { params: { id: string }; result: AiView };
  ai_default_set: { params: { id: string }; result: AiView };
  undo: { params: { undo: UndoToken }; result: Outcome };
  devices_list: { params: null; result: DevicesView };
  device_pair_start: { params: { kind: DeviceKind }; result: DevicesView };
  device_pair_cancel: { params: null; result: DevicesView };
  device_remove: { params: { id: string }; result: DevicesView };
  /** NEW */
  device_rename: { params: { id: string; name: string }; result: DevicesView };
  browser_access_set: { params: { enabled: boolean }; result: DevicesView };
  /** NEW */
  storage_info: { params: null; result: StorageInfo };
};

export interface Engine {
  call<M extends keyof EngineApi>(
    method: M,
    params: EngineApi[M]['params'],
  ): Promise<EngineApi[M]['result']>;
}
