// A model is known by its id; what is shown is the part after the slash.

/** Up to this many are offered side by side; more are chosen from a list with a find field. */
export const CHIPS = 4;

/** No id: the profile says which, where no list of its models is known. */
export const OWN_MODEL = 'Its own default';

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

/** Spaces and hyphens are no matter: "v4 pro" finds "V4-Pro". */
const plain = (text: string) => text.toLowerCase().replace(/[\s_-]/g, '');

export const matching = <T extends { id: string }>(list: T[], typed: string): T[] => {
  const q = plain(typed);
  return q ? list.filter((m) => plain(m.id).includes(q)) : list;
};
