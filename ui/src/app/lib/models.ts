// A model is known by its id; what is shown is the part after the slash.
import type { ChatRow, Profile } from './contract';

/** Up to this many are offered side by side; more are chosen from a list with a find field. */
export const CHIPS = 4;

/** No id: no model is asked for, so the tool takes the one it takes in the terminal. */
export const OWN_MODEL = 'Default';
export const AS_TERMINAL = 'as in the terminal';

export const modelName = (id: string): string =>
  id.slice(id.lastIndexOf('/') + 1) || id || OWN_MODEL;

export type Model = { id: string; name: string; full?: string };

/** What can be chosen of a profile: never nothing. */
export function named(known: string[]): Model[] {
  const ids = known.length ? known : [''];
  const seen = new Map<string, number>();
  for (const id of ids) seen.set(modelName(id), (seen.get(modelName(id)) ?? 0) + 1);
  return ids.map((id) => {
    const name = modelName(id);
    return seen.get(name)! > 1 ? { id, name, full: id } : { id, name };
  });
}

/** What can be chosen for a chat: the tool's own default first, then every model. */
export const choices = (p: Pick<Ai, 'models' | 'harness' | 'defaultModel'>): Model[] => [
  {
    id: '',
    name: OWN_MODEL,
    full: p.defaultModel
      ? `${modelName(p.defaultModel)}, set in Settings`
      : p.harness === 'address'
        ? undefined
        : AS_TERMINAL,
  },
  ...(p.models.length ? named(p.models) : []),
];

/** The model a new chat starts with: what was picked for the account's newest chat, else the default. */
export function lastModel(profile: Ai | undefined, rows: Used[]): string {
  const newest = rows.filter((r) => r.profile === profile?.id).sort((a, b) => b.at - a.at)[0];
  return profile?.models.includes(newest?.chosen ?? '') ? newest!.chosen! : '';
}

/** Spaces and hyphens are no matter: "v4 pro" finds "V4-Pro". */
const plain = (text: string) => text.toLowerCase().replace(/[\s_-]/g, '');

export const matching = <T extends { id: string }>(list: T[], typed: string): T[] => {
  const q = plain(typed);
  return q ? list.filter((m) => plain(m.id).includes(q)) : list;
};

type Ai = Pick<Profile, 'id' | 'name' | 'harness' | 'models' | 'defaultModel'>;
type Used = Pick<ChatRow, 'profile' | 'chosen' | 'at'>;
/** One thing to choose: a model of one account. */
export type Option = Model & { profile: string; account: string };
/** A harness with every model of every account it has. */
export type Group = { harness: Ai['harness']; name: string; accounts: number; options: Option[] };

const words = (typed: string) => typed.split(/\s+/).map(plain).filter(Boolean);
/** Whether every word typed is in the account's name or the model's: "mycl hai" is myclaude's haiku. */
const fits = (o: Option, typed: string, more = '') => {
  const all = [plain(o.account), plain(o.id || o.name), plain(more)];
  return words(typed).every((w) => all.some((x) => x.includes(w)));
};
export const found = (g: Group, typed: string): Option[] =>
  g.options.filter((o) => fits(o, typed, g.name));

/** The accounts by harness, in the order they were added. */
export function grouped(list: Ai[], names: Record<string, string>): Group[] {
  const all = new Map<string, Group>();
  for (const p of list) {
    const name = names[p.harness] ?? p.harness;
    const g = all.get(p.harness) ?? { harness: p.harness, name, accounts: 0, options: [] };
    g.accounts += 1;
    g.options.push(...choices(p).map((m) => ({ ...m, profile: p.id, account: p.name })));
    all.set(p.harness, g);
  }
  return [...all.values()];
}

/**
 * The harness to show for what is typed: the one shown while something of it fits, then one whose
 * name begins so, then any with a fit. Where nothing fits it stays.
 */
export function jump(list: Group[], on: Group, typed: string): Group {
  const first = words(typed)[0];
  if (!first || on.options.some((o) => fits(o, typed))) return on;
  const some = [on, ...list].filter((g) => found(g, typed).length);
  return some.find((g) => plain(g.name).startsWith(first)) ?? some[0] ?? on;
}

/** What chats last used of this harness, newest first. */
export function lately(g: Group, rows: Used[], most = 3): Option[] {
  const seen = new Set<Option>();
  for (const c of [...rows].sort((a, b) => b.at - a.at)) {
    const o = g.options.find((x) => x.profile === c.profile && !!c.chosen && x.id === c.chosen);
    if (o) seen.add(o);
  }
  return [...seen].slice(0, most);
}
