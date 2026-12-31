import type { ChatRow } from '../lib/contract';
import type { Groups } from '../lib/words';

export type HomeRow = { id: string; group: 'needs' | 'working' | 'rest' | 'ask'; chat?: ChatRow };

/** Home's list: the groups, narrowed by what is typed, then the offer to ask it. */
export function homeList(g: Groups, typed: string, away: boolean): HomeRow[] {
  const q = typed.trim().toLowerCase();
  const list: HomeRow[] = (['needs', 'working', 'rest'] as const).flatMap((group) =>
    g[group]
      .filter((chat) => chat.title.toLowerCase().includes(q))
      .map((chat) => ({ id: chat.id, group, chat })),
  );
  if (q && !away) list.push({ id: 'ask', group: 'ask' });
  return list;
}
