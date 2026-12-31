// The engine's side of Settings with invented data, for tests and the dev page.
import { DEFAULT_SETTINGS } from '../../lib/client/defaults';
import type { AiConnection, CoreSettings, DevicesView, Engine, EngineApi } from './engine';

export const SETTINGS: CoreSettings = {
  ...DEFAULT_SETTINGS,
  theme: 'dark',
  textSize: 'standard',
  openAtLogin: true,
  openFirst: 'home',
  askBeforeStop: true,
  soundWhenDone: false,
  reduceMotion: false,
  navigation: 'dock',
  notifyDone: true,
  notifyNeeds: true,
  notifyFailed: true,
  quietHours: false,
  quietFrom: '22:00',
  quietTo: '07:00',
  keepActivity: 'forever',
};

const tool = (
  id: string,
  name: string,
  t: 'claude' | 'codex' | 'command_code',
  account: string,
  models: string[],
  isDefault = false,
): AiConnection => ({
  id,
  name,
  target: { kind: 'tool', tool: t, model: models[0]!, token_file: null },
  hasKey: false,
  status: { state: 'untested' },
  isDefault,
  account,
  models,
});

export function fakeEngine(state: { fail?: boolean; long?: boolean } = {}) {
  const calls: [string, unknown][] = [];
  let settings = { ...SETTINGS };
  let connections: AiConnection[] = [
    tool(
      'work',
      state.long ? `Claude ${'for a very long client name '.repeat(4)}` : 'Claude work',
      'claude',
      'you@studio.example',
      ['Opus 5.6', 'Sonnet 5.6', 'Haiku 5.5'],
      true,
    ),
    tool('home', 'Claude personal', 'claude', 'you@home.example', ['Sonnet 5.6', 'Opus 5.6']),
    tool('codex', 'Codex', 'codex', 'you@home.example', ['GPT 6 Luna', 'GPT 5.6 Luna']),
    tool('cmd', 'Command Code', 'command_code', 'Key kept on this Mac', [
      'DeepSeek V4.1 Flash',
      'DeepSeek V4',
    ]),
  ];
  const devices: DevicesView = {
    devices: [
      { id: 'd1', name: 'Pixel', kind: 'android', connected: true, lastSeen: null, current: false },
      {
        id: 'd2',
        name: 'iPad',
        kind: 'browser',
        connected: false,
        lastSeen: '2026-12-27T18:00',
        current: false,
      },
    ],
    pairing: null,
    browser: { enabled: false, state: 'off', address: null },
  };
  let removed: AiConnection[] = [];
  let next = 0;
  const view = () => ({ tools: true, connections: structuredClone(connections), modules: [] });
  const dev = () => structuredClone(devices);
  const run: { [M in keyof EngineApi]: (p: EngineApi[M]['params']) => EngineApi[M]['result'] } = {
    activity_page: ({ before, words }) => {
      const entry = (
        id: number,
        module: string | null,
        title: string,
        detail: string,
        at: string,
      ) => ({
        id,
        module,
        title,
        detail,
        at,
        device: 'MacBook',
        state: 'done' as const,
        count: 1,
        kind: 'engine',
        item: null,
        here: true,
        undo: null,
        undoneAt: null,
      });
      const all = [
        entry(5, null, 'Pixel paired', 'home Wi-Fi', '2026-12-31T00:16'),
        entry(4, 'chat', 'Message sent', 'Sort the seed list', '2026-12-31T00:14'),
        entry(3, null, 'Default AI connection changed', 'Claude work', '2026-12-31T00:12'),
        entry(2, null, 'Browser access', 'Turned on', '2026-12-30T21:00'),
        entry(1, null, 'Lemnos started', 'Version 0.1.0', '2026-12-30T09:00'),
      ];
      const w = (words ?? '').toLowerCase();
      return {
        entries: all.filter(
          (e) => (!before || e.id < before) && `${e.title} ${e.detail}`.toLowerCase().includes(w),
        ),
        next: null,
        modules: [],
        devices: [],
      };
    },
    engine_info: () => ({
      version: '0.1.0',
      deviceName: 'MacBook',
      dataFolder: '~/Library/Application Support/Lemnos',
      sandbox: true,
      platform: 'macos' as const,
      status: { state: 'ready' as const },
      notice: null,
      contract: '',
    }),
    settings_get: () => ({ ...settings }),
    settings_set: ({ patch }) => {
      settings = { ...settings, ...patch };
      return { ...settings };
    },
    ai_view: view,
    ai_connection_save: ({ draft }) => {
      const at = connections.findIndex((c) => c.id === draft.id);
      if (at >= 0)
        connections[at] = { ...connections[at]!, name: draft.name, target: draft.target };
      else {
        next += 1;
        connections.push({
          id: `new${next}`,
          name: draft.name,
          target: draft.target,
          hasKey: !!draft.key,
          status: { state: 'untested' },
          isDefault: false,
          models: [],
        });
      }
      return view();
    },
    ai_connection_test: ({ id }) => {
      for (const c of connections)
        if (c.id === id)
          c.status =
            c.target.kind === 'endpoint'
              ? { state: 'failed', reason: 'The address did not answer.' }
              : { state: 'working' };
      return view();
    },
    ai_default_set: ({ id }) => {
      for (const c of connections) c.isDefault = c.id === id;
      return view();
    },
    ai_connection_remove: ({ id }) => {
      removed = connections.filter((c) => c.id === id);
      connections = connections.filter((c) => c.id !== id);
      return { message: 'Removed', undo: { module: 'core', token: id } };
    },
    undo: () => {
      connections.push(...removed);
      removed = [];
      return { message: 'Undone', undo: null };
    },
    devices_list: dev,
    device_pair_start: ({ kind }) => {
      let qr = '';
      let seed = 7;
      for (let y = 0; y < 21; y++)
        for (let x = 0; x < 21; x++) {
          seed = (seed * 16807) % 2147483647;
          if (seed / 2147483647 > 0.52) qr += `M${x} ${y}h1v1h-1z`;
        }
      devices.pairing = {
        kind,
        qr,
        qrSize: 21,
        address: '192.168.1.20:47900',
        code: '48210937',
        secondsLeft: 120,
      };
      return dev();
    },
    device_pair_cancel: () => {
      devices.pairing = null;
      return dev();
    },
    device_remove: ({ id }) => {
      devices.devices = devices.devices.filter((d) => d.id !== id);
      return dev();
    },
    device_rename: ({ id, name }) => {
      for (const d of devices.devices) if (d.id === id) d.name = name;
      return dev();
    },
    browser_access_set: ({ enabled }) => {
      devices.browser = enabled
        ? { enabled, state: 'ready', address: 'https://macbook.example.ts.net' }
        : { enabled, state: 'off', address: null };
      return dev();
    },
    storage_info: () => ({ chats: 45_000_000, activity: 3_000_000, settings: 20_000 }),
  };
  const engine: Engine = {
    async call(method, params) {
      if (state.fail) throw new Error('Could not reach the engine.');
      calls.push([method, params]);
      return (run[method] as (p: unknown) => never)(params);
    },
  };
  return { engine, calls };
}
