// "/name" at the start of a message is a skill, where the chosen AI has one so named.
import type { Skill } from './contract';

/** The first word, where it is shaped like a skill: "/tmp/a.txt" is not. */
export const firstSkill = (text: string): string | undefined =>
  /^\/([^\s/]+)(?=\s|$)/.exec(text)?.[1];

/** What is typed after "/" while it is still one word; undefined where no list is wanted. */
export const skillQuery = (text: string): string | undefined => /^\/([^\s/]*)$/.exec(text)?.[1];

/** By name first, then by description. */
export function narrowed(list: Skill[], typed: string): Skill[] {
  const q = typed.toLowerCase();
  const rank = (s: Skill) => {
    const name = s.name.toLowerCase();
    if (name.startsWith(q)) return 0;
    if (name.includes(q)) return 1;
    return s.description.toLowerCase().includes(q) ? 2 : 3;
  };
  return list.filter((s) => rank(s) < 3).sort((a, b) => rank(a) - rank(b));
}

function distance(a: string, b: string): number {
  let row = [...Array(b.length + 1).keys()];
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++)
      next[j] = Math.min(
        next[j - 1]! + 1,
        row[j]! + 1,
        row[j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1),
      );
    row = next;
  }
  return row[b.length]!;
}

/** The skill most like the one missing, where one is near enough to offer. */
export function closest(list: Skill[], name: string): string | undefined {
  const near = list
    .map((s) => ({
      name: s.name,
      far: s.name.includes(name) || name.includes(s.name) ? 1 : distance(s.name, name),
    }))
    .sort((a, b) => a.far - b.far)[0];
  return near && near.far <= Math.max(1, Math.floor(name.length / 3)) ? near.name : undefined;
}

/** What goes to the engine. A skill that was picked and is missing goes as plain words. */
export function asSent(
  text: string,
  has: Skill[],
  picked?: string,
): { text: string; skill?: string } {
  const name = firstSkill(text);
  if (!name) return { text };
  if (has.some((s) => s.name === name)) return { text, skill: name };
  return { text: name === picked ? text.slice(1) : text };
}
