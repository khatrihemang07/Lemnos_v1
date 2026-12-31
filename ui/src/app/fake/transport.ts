// A pretend engine behind the real client: chats, Activity, Analysis and Settings on invented
// data. For the dev page and the tests.
import { CONTRACT } from '../../lib/client/bindings';
import type {
  Access,
  DeviceInfo,
  MacAccess,
  NoticeStatus,
  Notices,
  Saved,
  Transport,
} from '../../lib/client/transport';
import { CONTRACT as CHAT } from '../../modules/chat/types';
import { fakeClient as activityFake } from '../activity/fake';
import type { CoreSettings } from '../settings/engine';
import { fakeEngine } from '../settings/fake';
import { FakeClient, type Mode } from './fake';

export type Options = {
  mode?: Mode;
  device?: Partial<DeviceInfo>;
  host?: boolean;
  settings?: Partial<CoreSettings>;
  /** Only one device is paired. */
  only?: boolean;
};

/** Settings' invented connections under the names the invented chats use. */
const IDS: Record<string, string> = {
  work: 'claude-work',
  home: 'claude-personal',
  cmd: 'command',
};
const theirs = (id: string) => Object.keys(IDS).find((k) => IDS[k] === id) ?? id;

export function fakeTransport(options: Options = {}) {
  const device: DeviceInfo = {
    platform: 'macos',
    name: 'This Mac',
    role: 'engine',
    engineName: null,
    removed: false,
    canPair: false,
    ...options.device,
  };
  const chats = new FakeClient(options.mode ?? 'home');
  const others = activityFake();
  const { engine } = fakeEngine();
  const calls: [string, unknown][] = [];
  const listeners = new Set<(modules: string[] | null) => void>();
  const copies = new Map<string, Saved>();
  const made = new Map<string, unknown>();
  let settings: CoreSettings | null = null;
  const state = {
    /** The engine does not answer. */
    silent: false,
    contract: CONTRACT as string,
    chatContract: CHAT as string,
    engine: 'ready' as 'ready' | 'no_engine',
    /** This method's answer is lost: see `checking` and `answerLost`. */
    lose: '',
    /** A change never reaches the Mac. */
    unsent: false,
    /** The Mac no longer holds what the saved copies say. */
    stale: false,
    /** The Mac is slow to say anything, until `release`. */
    holding: false,
    /** The Mac has removed this device and says so at the next call. */
    removing: false,
    /** Acts arrive and are run, and their answers are lost. */
    swallow: false,
    /** The connection goes as soon as an act is answered: what follows fails, or never ends. */
    after: '' as '' | 'silent' | 'hang',
    /** No AI is set up. */
    noProfiles: false,
    /** When set, Command Code offers this many models. */
    models: 0,
    /** How much older than read the saved copies claim to be, in ms. */
    old: 0,
  };
  const many = () =>
    Array.from({ length: state.models }, (_, i) =>
      i % 9 === 8
        ? `mirror-${i}/DeepSeek-V4-Pro`
        : `maker/${['DeepSeek-V4-Pro', 'Kimi-K3', 'GLM-5.2-thinking-preview-20261201', 'Qwen4-Coder'][i % 4]}${i > 3 ? `-${i}` : ''}`,
    );
  const checkers = new Set<() => void>();
  let answerLost = () => {};
  let release = () => {};
  let held: Promise<void> | null = null;
  const wait = () => {
    held ??= new Promise<void>((resolve) => {
      release = () => {
        state.holding = false;
        held = null;
        resolve();
      };
    });
    return held;
  };
  const ownLook = (method: string, params: unknown) =>
    method === 'settings_set' &&
    device.role === 'companion' &&
    Object.keys((params as { patch: object }).patch).every((k) =>
      ['theme', 'textSize', 'reduceMotion'].includes(k),
    );
  const tell = (modules: string[] | null = null) => {
    for (const l of listeners) l(modules);
  };
  chats.onChange(() => tell(['chat']));
  const unreachable = { code: 'unreachable', message: 'Could not reach your Mac.' };
  const key = (method: string, params: unknown) => `${method} ${JSON.stringify(params)}`;

  async function answer(method: string, params: unknown): Promise<unknown> {
    const p = (params ?? {}) as Record<string, never>;
    if (method === 'engine_info')
      return {
        version: '0.1.0',
        deviceName: 'MacBook',
        dataFolder: '~/Library/Application Support/Lemnos',
        contract: state.contract,
        sandbox: true,
        status: { state: state.engine },
        notice: null,
        platform: 'macos',
      };
    if (method === 'modules_list')
      return [{ id: 'chat', name: 'Chat', status: { state: 'on' }, contract: state.chatContract }];
    if (method === 'settings_get' || method === 'settings_set') {
      const held: CoreSettings = settings ?? {
        ...(await engine.call('settings_get', null)),
        ...options.settings,
      };
      settings = held;
      if (method === 'settings_set') Object.assign(held, (p as unknown as { patch: object }).patch);
      return { ...held };
    }
    if (method === 'module_query') {
      const { name, input } = p as unknown as { name: string; input: never };
      return ['activity', 'run', 'analysis'].includes(name)
        ? others.client.query(name as 'activity', input)
        : name === 'profiles'
          ? state.noProfiles
            ? []
            : (await chats.profiles()).map((x) =>
                state.models && x.id === 'command' ? { ...x, models: many() } : x,
              )
          : name === 'step'
            ? chats.query('step', input).catch(() => others.client.query('step' as 'run', input))
            : chats.query(name as 'list', input);
    }
    if (method === 'module_act') {
      const { name, input, request } = p as unknown as {
        name: 'send';
        input: never;
        request?: string;
      };
      // A number is run once, and answered with what was answered then.
      const held = request ? made.get(request) : undefined;
      if (held) return held;
      const said = (await chats.act(name, input)) as unknown;
      const outcome = { message: typeof said === 'string' ? said : '', undo: null };
      if (request) made.set(request, outcome);
      return outcome;
    }
    if (method.startsWith('device') && options.only) {
      const view = (await engine.call(method as 'devices_list', params as never)) as {
        devices: unknown[];
      };
      return { ...view, devices: view.devices.slice(0, 1) };
    }
    const id = (p as { id?: string }).id;
    const out = await engine.call(
      method as 'ai_view',
      (id ? { ...p, id: theirs(id) } : params) as never,
    );
    const view = out as unknown as { connections?: { id: string; models?: string[] }[] };
    for (const c of view?.connections ?? []) {
      c.id = IDS[c.id] ?? c.id;
      if (state.models && c.id === 'command') c.models = many();
    }
    return out;
  }

  const opening = new Set<(chat: string) => void>();
  const changing = new Set<() => void>();
  /** The device's side of notices, and what the interface has said to it. */
  const notices = {
    status: { on: false, permission: 'prompt', restricted: false, exempt: false } as NoticeStatus,
    /** How often Android's question about the background was opened. It is answered yes. */
    asked: 0,
    /** What the person answers when asked. */
    answer: 'granted' as NoticeStatus['permission'],
    set: [] as boolean[],
    shown: [] as (string | null)[],
    tapped: null as string | null,
    opens: [] as boolean[],
    tap(chat: string) {
      notices.tapped = chat;
      for (const l of opening) l(chat);
    },
    changed() {
      for (const l of changing) l();
    },
  };
  const controls: Notices = {
    async status(on) {
      if (on !== undefined) {
        notices.set.push(on);
        const { permission } = notices.status;
        notices.status = {
          ...notices.status,
          on,
          permission: on && permission === 'prompt' ? notices.answer : permission,
        };
      }
      return { ...notices.status };
    },
    shown: (chat) => void notices.shown.push(chat),
    async opened() {
      const chat = notices.tapped;
      notices.tapped = null;
      return chat;
    },
    async openSettings(background) {
      notices.opens.push(background);
    },
    async askExemption() {
      notices.asked++;
      notices.status = { ...notices.status, exempt: true };
    },
    onOpen(listener) {
      opening.add(listener);
      return () => opening.delete(listener);
    },
    onChanged(listener) {
      changing.add(listener);
      return () => changing.delete(listener);
    },
  };

  /** Mac access: what is on, and which lists were asked to be opened. */
  const access = {
    status: { fullDisk: false, accessibility: false, screenRecording: false } as MacAccess,
    opens: [] as (keyof MacAccess)[],
  };
  const reach: Access = {
    status: async () => ({ ...access.status }),
    open: async (place) => void access.opens.push(place),
    onChanged(listener) {
      window.addEventListener('focus', listener);
      return () => window.removeEventListener('focus', listener);
    },
  };

  const transport: Transport = {
    host: options.host ?? false,
    notices: options.host || device.platform === 'android' ? controls : undefined,
    access: options.host && device.platform !== 'android' ? reach : undefined,
    shown: () => calls.push(['shown', null]),
    device: async () => ({ ...device }),
    async send(method, params) {
      calls.push([method, params]);
      if (state.holding) await wait();
      // A phone or browser keeps its own look, whether or not the Mac answers.
      if (ownLook(method, params)) return answer(method, params);
      if (state.silent) throw unreachable;
      if (
        state.after === 'hang' &&
        method !== 'module_act' &&
        calls.some((c) => c[0] === 'module_act')
      )
        return new Promise(() => {});
      if (state.removing) {
        Object.assign(device, { role: 'none', removed: true, canPair: true });
        throw { code: 'not_paired', message: 'This device is not paired with your Mac.' };
      }
      if (state.unsent && method === 'module_act') throw unreachable;
      if (state.lose === method)
        return new Promise((_, reject) => {
          answerLost = () => {
            state.lose = '';
            reject({
              code: 'unconfirmed',
              message: 'Your Mac did not confirm this. Check before trying again.',
            });
          };
        });
      const value = await answer(method, params);
      if (state.after === 'silent' && method === 'module_act') state.silent = true;
      if (state.swallow && method === 'module_act')
        throw {
          code: 'unconfirmed',
          message: 'Your Mac did not confirm this. Check before trying again.',
        };
      if (device.role === 'companion')
        copies.set(key(method, params), {
          value: structuredClone(value),
          at: Date.now(),
          contract: method === 'module_query' ? state.chatContract : state.contract,
        });
      return value;
    },
    saved: async (method, params) => {
      const copy = copies.get(key(method, params));
      return copy
        ? { ...copy, at: copy.at - state.old, current: state.stale ? false : undefined }
        : null;
    },
    onChecking(listener) {
      checkers.add(listener);
      return () => checkers.delete(listener);
    },
    subscribe(onChange) {
      listeners.add(onChange);
      return () => listeners.delete(onChange);
    },
    pair: {
      async scan() {
        Object.assign(device, { role: 'companion', engineName: 'Sam’s MacBook', removed: false });
        return { ...device };
      },
      async code(_address, code) {
        if (code === '00000000') throw { code: 'validation', message: 'That code is not right.' };
        Object.assign(device, { role: 'companion', engineName: 'Sam’s MacBook', removed: false });
        return { ...device };
      },
      async leave() {
        device.role = 'none';
        return { ...device };
      },
    },
  };
  return {
    transport,
    notices,
    access,
    chats,
    device,
    calls,
    state,
    tell,
    checking: () => {
      for (const l of checkers) l();
    },
    answerLost: () => answerLost(),
    release: () => release(),
  };
}
