// Everything Settings asks of the engine: AI connections, devices, pairing and settings. The names
// and shapes are those generated from Rust (`make bindings`).
import type { Api, CoreSettings } from '../../lib/client/bindings';

export type {
  ActivityEntry,
  ActivityPage,
  AiConnection,
  AiDraft,
  AiStatus,
  AiTarget,
  AiTool,
  AiView,
  BrowserAccess,
  CoreSettings,
  DeviceKind,
  DevicesView,
  EngineInfo,
  Outcome,
  PairedDevice,
  PairingCode,
  StorageInfo,
  UndoToken,
} from '../../lib/client/bindings';

export type Theme = CoreSettings['theme'];
export type TextSize = CoreSettings['textSize'];

type Uses =
  | 'activity_page'
  | 'engine_info'
  | 'settings_get'
  | 'settings_set'
  | 'ai_view'
  | 'ai_connection_save'
  | 'ai_connection_remove'
  | 'ai_connection_test'
  | 'ai_default_set'
  | 'undo'
  | 'devices_list'
  | 'device_pair_start'
  | 'device_pair_cancel'
  | 'device_remove'
  | 'device_rename'
  | 'browser_access_set'
  | 'storage_info';

export type EngineApi = Pick<Api, Uses>;

export interface Engine {
  call<M extends keyof EngineApi>(
    method: M,
    params: EngineApi[M]['params'],
  ): Promise<EngineApi[M]['result']>;
}
