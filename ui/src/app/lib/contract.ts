// The types of docs/chat-contract.md, written by hand until Rust generates them, and the
// `Client` that every screen is given. Screens never reach the engine any other way.

export type Harness = 'claude' | 'codex' | 'commandCode' | 'address';
export type StepKind = 'think' | 'read' | 'change' | 'run' | 'web' | 'helper' | 'plan' | 'other';
export type StepState = 'working' | 'done' | 'failed' | 'blocked';
export type FileChange = { path: string; added?: number; removed?: number; diff?: string };
export type Link = { title: string; url: string };
export type Usage = {
  input: number;
  cacheRead: number;
  cacheWrite: number;
  output: number;
  usd?: number;
  estimated: boolean;
};
export type StepReport = {
  key: string;
  parent?: string;
  kind: StepKind;
  label: string;
  state: StepState;
  command?: string;
  output?: string;
  exitCode?: number;
  files?: FileChange[];
  links?: Link[];
  thinking?: string;
  reason?: string;
};

export type ChatState =
  | 'idle'
  | 'queued'
  | 'working'
  | 'limited'
  | 'waiting'
  | 'failed'
  | 'stopped'
  | 'interrupted';
export type ChatRow = {
  id: string;
  title: string;
  state: ChatState;
  unread: boolean;
  pinned: boolean;
  archived: boolean;
  profile: string;
  harness: Harness;
  model?: string;
  folder: string;
  latest: string;
  at: number;
  began?: number;
  step?: string;
  queuePlace?: number;
  resetsAt?: number;
  reason?: string;
};
export type Message = {
  id: string;
  rev: number;
  from: 'user' | 'ai';
  text: string;
  at: number;
  run?: string;
  harness?: Harness;
  state: 'sent' | 'writing' | 'done';
};
export type Step = StepReport & {
  id: string;
  run: string;
  rev: number;
  began: number;
  ended?: number;
  trimmed: boolean;
};
export type RunRow = {
  id: string;
  chat: string;
  title: string;
  ask: string;
  profile: string;
  harness: Harness;
  model?: string;
  outcome: 'working' | 'done' | 'failed' | 'stopped' | 'limited' | 'interrupted';
  reason?: string;
  began: number;
  ended?: number;
  usage?: Usage;
  blocked: number;
  files: string[];
  steps: number;
};
export type ChatView = {
  chat: ChatRow;
  rev: number;
  messages: Message[];
  runs: RunRow[];
  steps: Step[];
};
export type RunView = { run: RunRow; answer: string; rev: number; steps: Step[] };
export type ActivityFilter = 'all' | 'files' | 'commands' | 'web' | 'trouble';
export type Analysis = {
  usd?: number;
  previousUsd?: number;
  estimated: boolean;
  unpriced: number;
  days: { day: string; byHarness: Partial<Record<Harness, number>>; runs: number }[];
  harnesses: {
    harness: Harness;
    runs: number;
    finished: number;
    medianMs?: number;
    usdPerRun?: number;
  }[];
  failures: {
    reason: string;
    runs: number;
    last: string;
    byHarness: Partial<Record<Harness, number>>;
  }[];
  longest: RunRow[];
};

/** `module_query('chat', name, input)` */
export type Queries = {
  list: { input: { archived?: boolean }; answer: ChatRow[] };
  chat: { input: { id: string; after?: number }; answer: ChatView };
  activity: {
    input: { filter?: ActivityFilter; search?: string; before?: number };
    answer: { runs: RunRow[]; counts: Record<ActivityFilter, number>; more: boolean };
  };
  run: { input: { id: string; after?: number }; answer: RunView };
  analysis: { input: { days: 7 | 30; harness?: Harness; day?: string }; answer: Analysis };
  folders: { input: Record<string, never>; answer: string[] };
  profiles: { input: Record<string, never>; answer: Profile[] };
};

type OneChat = { chat: string };
type Nothing = Record<string, never>;
/** `module_act('chat', name, input)` */
export type Acts = {
  send: {
    input: { chat?: string; text: string; profile?: string; model?: string; folder?: string };
    answer: string;
  };
  stop: { input: OneChat; answer: undefined };
  stopAll: { input: Nothing; answer: undefined };
  carryOn: { input: OneChat; answer: undefined };
  giveTo: { input: { chat: string; profile: string; model?: string }; answer: undefined };
  wait: { input: OneChat; answer: undefined };
  cancelWait: { input: OneChat; answer: undefined };
  rename: { input: { chat: string; title: string }; answer: undefined };
  pin: { input: { chat: string; on: boolean }; answer: undefined };
  archive: { input: { chat: string; on: boolean }; answer: undefined };
  read: { input: { chat: string; on: boolean }; answer: undefined };
  delete: { input: OneChat; answer: undefined };
  deleteAll: { input: Nothing; answer: undefined };
  export: { input: Nothing; answer: unknown };
};

/** A connection the `@` picker offers. `ChatRow.profile` is its `id`. */
export type Profile = {
  id: string;
  name: string;
  harness: Harness;
  models: string[];
  isDefault: boolean;
};

export type Device = {
  kind: 'mac' | 'android' | 'browser';
  /** A companion that cannot reach the Mac: it reads its saved copy only. */
  away: boolean;
  /** It shows its saved copy while the Mac is being asked; `away` is set too. */
  checking?: boolean;
  /** A phone or browser paired with a Mac, not the Mac itself. */
  companion?: boolean;
  /** When the saved copy was taken. */
  savedAt?: number;
};

/** One item of a context menu; '-' is a line. */
export type MenuItem =
  | {
      label: string;
      key?: string;
      run?: () => void;
      danger?: boolean;
      off?: boolean;
      check?: boolean;
      sub?: MenuItem[];
    }
  | '-';

export interface Client {
  query<N extends keyof Queries>(
    name: N,
    input: Queries[N]['input'],
  ): Promise<Queries[N]['answer']>;
  act<N extends keyof Acts>(name: N, input: Acts[N]['input']): Promise<Acts[N]['answer']>;
  /** Called after anything changes, the device's state included. Returns the way to stop. */
  onChange(listener: () => void): () => void;
  device(): Device;
  profiles(): Promise<Profile[]>;
  /** The Mac app shows system menus here; without it the drawn menu is used. */
  contextMenu?(items: MenuItem[], at: { x: number; y: number }): void;
  /** The Mac app's folder dialog; without it a path is typed. */
  pickFolder?(): Promise<string | undefined>;
}
