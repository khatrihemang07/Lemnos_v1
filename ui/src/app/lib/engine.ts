// The chat contract over the engine: `module_query` and `module_act` on 'chat', the profiles
// from `ai_view`, and the saved copy where a phone cannot reach its Mac.
import { ApiError, type Client as Link } from '../../lib/client/client';
import { CONTRACT } from '../../modules/chat/types';
import type { AiView } from '../settings/engine';
import type { Acts, Client, Device, MenuItem, Profile, Queries } from './contract';

/** How the device stands with its engine, as the session knows it. */
export type Standing = {
  device(): Device;
  /** Why changes are off, or null. */
  refusal(): string | null;
  /** Reads come from the saved copy without asking the engine first. */
  savedFirst(): boolean;
  companion(): boolean;
  /** The engine did not answer. */
  lost(): void;
  reached(): void;
  /** The engine no longer knows this device. */
  unpaired(): void;
};

/** What a device kind has that a browser does not. */
export type Native = Pick<Client, 'contextMenu' | 'pickFolder'>;

const PROFILES = 'lemnos.profiles';
const NOT_SENT = 'Your Mac did not answer, so nothing was changed.';

const harness = { claude: 'claude', codex: 'codex', command_code: 'commandCode' } as const;

export function profilesOf(view: AiView): Profile[] {
  return view.connections.map((c) => ({
    id: c.id,
    name: c.name,
    harness: c.target.kind === 'tool' ? harness[c.target.tool] : 'address',
    models: c.models?.length ? c.models : c.target.model ? [c.target.model] : [],
    isDefault: c.isDefault,
  }));
}

const remembered = (): Profile[] => {
  try {
    return JSON.parse(localStorage.getItem(PROFILES) ?? '[]');
  } catch {
    return [];
  }
};

const code = (e: unknown) => (e instanceof ApiError ? e.code : null);

export class EngineClient implements Client {
  #listeners = new Set<() => void>();
  contextMenu?: (items: MenuItem[], at: { x: number; y: number }) => void;
  pickFolder?: () => Promise<string | undefined>;

  constructor(
    private link: Link,
    private standing: Standing,
    native: Native = {},
  ) {
    this.contextMenu = native.contextMenu;
    this.pickFolder = native.pickFolder;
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
    if (!copy || copy.contract !== CONTRACT)
      throw new ApiError('unreachable', 'Could not reach your Mac.');
    return copy.value as Queries[N]['answer'];
  }

  async act<N extends keyof Acts>(name: N, input: Acts[N]['input']): Promise<Acts[N]['answer']> {
    const refused = this.standing.refusal();
    if (refused) throw new Error(refused);
    try {
      const outcome = await this.link.call('module_act', { module: 'chat', name, input });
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

  async profiles(): Promise<Profile[]> {
    if (this.standing.savedFirst()) return remembered();
    try {
      const profiles = profilesOf((await this.link.call('ai_view', null)) as unknown as AiView);
      try {
        localStorage.setItem(PROFILES, JSON.stringify(profiles));
      } catch {
        // Names are then not shown while the Mac is away.
      }
      return profiles;
    } catch (error) {
      if (code(error) !== 'unreachable') throw error;
      return remembered();
    }
  }
}
