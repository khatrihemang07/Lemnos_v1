// The chat module's types, generated from Rust (`make bindings`), and the `Client` that every
// screen is given. Screens never reach the engine any other way.
import type { Access, Notices } from '../../lib/client/transport';
import type * as Rust from '../../modules/chat/types';

/** Rust leaves out what it has not got, so nothing read is ever `null`. */
type Read<T> = T extends object ? { [K in keyof T]: Read<Exclude<T[K], null>> } : T;

export type Harness = Rust.Harness;
export type StepKind = Rust.StepKind;
export type StepState = Rust.StepState;
export type ChatState = Rust.ChatState;
export type ActivityFilter = Rust.ActivityFilter;
export type FileChange = Read<Rust.FileChange>;
export type Link = Read<Rust.Link>;
export type Usage = Read<Rust.Usage>;
export type StepReport = Read<Rust.StepReport>;
export type ChatRow = Read<Rust.ChatRow>;
export type Message = Read<Rust.Message>;
export type Question = Read<Rust.Question>;
export type Step = Read<Rust.Step>;
export type RunRow = Read<Rust.RunRow>;
export type ChatView = Read<Rust.ChatView>;
export type RunView = Read<Rust.RunView>;
export type Analysis = Read<Rust.Analysis>;
export type Profile = Read<Rust.Profile>;
export type Skill = Read<Rust.Skill>;

/** `module_query('chat', name, input)` */
export type Queries = {
  [N in keyof Rust.ChatQueries]: {
    input: Read<Rust.ChatQueries[N]['input']>;
    answer: Read<Rust.ChatQueries[N]['result']>;
  };
};

/** `module_act('chat', name, input)`; `send` answers with the chat's id, `export` with the file. */
export type Acts = {
  [N in keyof Rust.ChatActs]: {
    input: Rust.ChatActs[N]['input'];
    answer: N extends 'send' | 'export' ? string : undefined;
  };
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

/** What a phone that cannot reach its Mac says of something it never read. */
/** A browser saves nothing of the Mac's, nor how it was looked at. */
export const keeps = (device: Device) => !(device.kind === 'browser' && device.companion);

export const NOT_SAVED = 'Not saved on this phone yet.';

export interface Client {
  query<N extends keyof Queries>(
    name: N,
    input: Queries[N]['input'],
  ): Promise<Queries[N]['answer']>;
  /** `request` is the number an act is kept under, to be asked again without running twice. */
  act<N extends keyof Acts>(
    name: N,
    input: Acts[N]['input'],
    request?: string,
  ): Promise<Acts[N]['answer']>;
  /** Called after anything changes, the device's state included. Returns the way to stop. */
  onChange(listener: () => void): () => void;
  device(): Device;
  profiles(): Promise<Profile[]>;
  /** The Mac app shows system menus here; without it the drawn menu is used. */
  contextMenu?(items: MenuItem[], at: { x: number; y: number }): void;
  /** The Mac app's folder dialog; without it a path is typed. */
  pickFolder?(): Promise<string | undefined>;
  /** The Mac and phone apps' notices. */
  notices?: Notices;
  /** The Mac app's view of what macOS lets it reach. */
  access?: Access;
}

/** Said where there is nothing to show: a browser keeps no copy to speak of. */
export const notSaved = (device: Device) =>
  keeps(device) ? NOT_SAVED : 'This shows once your Mac answers.';
