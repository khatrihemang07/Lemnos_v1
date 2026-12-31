// The command bar's list and how it ranks what is typed.
export type Command = {
  id: string;
  group: 'Go to' | 'Do' | 'Chats';
  title: string;
  hint?: string;
  key?: string;
  words: string;
  run(): void;
};

export function find(list: Command[], query: string): Command[] {
  const q = query.trim().toLowerCase();
  if (!q) return list;
  const score = (x: Command) => {
    const t = x.title.toLowerCase();
    if (t.startsWith(q)) return 0;
    if (t.split(/\s+/).some((w) => w.startsWith(q))) return 1;
    if (t.includes(q)) return 2;
    return `${x.words} ${x.hint ?? ''}`.toLowerCase().includes(q) ? 3 : 9;
  };
  return list
    .map((x) => [score(x), x] as const)
    .filter(([s]) => s < 9)
    .sort((a, b) => a[0] - b[0])
    .map(([, x]) => x);
}
