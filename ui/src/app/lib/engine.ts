// The chat contract over the engine: `module_query` and `module_act` on 'chat', and the saved
// copy where a phone cannot reach its Mac.
import { ApiError, type Client as Link } from '../../lib/client/client';
import type { Access, Notices } from '../../lib/client/transport';
import { CONTRACT } from '../../modules/chat/types';
import {
  type Acts,
  type Client,
  type Device,
  type MenuItem,
  NOT_SAVED,
  type Profile,
  type Queries,
} from './contract';
import { unseen } from './unseen';

/** How the device stands with its engine, as the session knows it. */
export type Standing = {
  device(): Device;
  /** Why changes are off, or null. */
  refusal(): string | null;
  /** Reads come from the saved copy without asking the engine first. */
  savedFirst(): boolean;
  /** A saved copy read at `at` is being shown. */
  saw(at: number): void;
  companion(): boolean;
  /** The engine did not answer. */
  lost(): void;
  reached(): void;
  /** The engine no longer knows this device. */
  unpaired(): void;
};

/** What a device kind has that a browser does not. */
export type Native = Pick<Client, 'contextMenu' | 'pickFolder'>;

const NOT_SENT = 'Your Mac did not answer, so nothing was changed.';

const code = (e: unknown) => (e instanceof ApiError ? e.code : null);

export class EngineClient implements Client {
  #listeners = new Set<() => void>();
  contextMenu?: (items: MenuItem[], at: { x: number; y: number }) => void;
  pickFolder?: () => Promise<string | undefined>;
  notices?: Notices;
  access?: Access;

  constructor(
    private link: Link,
    private standing: Standing,
    native: Native = {},
  ) {
    this.contextMenu = native.contextMenu;
    this.pickFolder = native.pickFolder;
    this.notices = link.notices ?? undefined;
    this.access = link.access ?? undefined;
  }

  device(): Device {
    return this.standing.device();
  }

  onChange(listener: () => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  /** The engine said something changed: in these modules, or anywhere. */
  changed(modules: string[] | null = null): void {
    // Unheard while unseen: the session says it once when the page is shown.
    if (unseen()) return;
    if (modules && !modules.includes('chat') && !modules.includes('ai')) return;
    for (const listener of this.#listeners) listener();
  }

  async query<N extends keyof Queries>(
    name: N,
    input: Queries[N]['input'],
  ): Promise<Queries[N]['answer']> {
    const params = { module: 'chat', name, input };
    if (!this.standing.savedFirst()) {
      try {
        const value = await this.link.call('module_query', params);
        this.standing.reached();
        return value as Queries[N]['answer'];
      } catch (error) {
        if (code(error) === 'not_paired') this.standing.unpaired();
        if (code(error) !== 'unreachable') throw error;
        this.standing.lost();
        if (!this.standing.companion()) throw error;
      }
    }
    // Only a whole answer is saved: a part since a `rev` has no copy of its own.
    const { after: _, ...whole } = input as { after?: number };
    const copy = await this.link.saved('module_query', { ...params, input: whole });
    // An old one is shown too, also while the Mac is asked: under the time it was read.
    if (!copy || copy.contract !== CONTRACT) throw new ApiError('unreachable', NOT_SAVED);
    this.standing.saw(copy.at);
    return copy.value as Queries[N]['answer'];
  }

  async act<N extends keyof Acts>(
    name: N,
    input: Acts[N]['input'],
    request?: string,
  ): Promise<Acts[N]['answer']> {
    const refused = this.standing.refusal();
    if (refused) throw new Error(refused);
    try {
      const outcome = await this.link.call('module_act', {
        module: 'chat',
        name,
        input,
        ...(request ? { request } : {}),
      });
      this.standing.reached();
      // `send` answers with the chat's id and `export` with where it went, in the message.
      return (name === 'send' || name === 'export' ? outcome.message : undefined) as never;
    } catch (error) {
      // It may or may not have happened: read what is there now.
      if (code(error) === 'unconfirmed') this.changed();
      if (code(error) !== 'unreachable') throw error;
      this.standing.lost();
      throw this.standing.companion() ? new ApiError('unreachable', NOT_SENT) : error;
    }
  }

  profiles(): Promise<Profile[]> {
    return this.query('profiles', {});
  }
}
