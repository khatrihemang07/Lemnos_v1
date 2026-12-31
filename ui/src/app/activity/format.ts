import type { Harness, Profile } from '../lib/contract';
import { duration } from '../lib/words';

export const HARNESS_NAMES: Record<Harness, string> = {
  claude: 'Claude',
  codex: 'Codex',
  commandCode: 'Command Code',
  address: 'Your own address',
};

export const num = (n: number) => n.toLocaleString('en-GB');
export const plural = (n: number, word: string) => `${num(n)} ${word}${n === 1 ? '' : 's'}`;

export const dur = (ms: number): string => duration(ms, true);

export const usd = (n: number) => `$${n.toFixed(2)}`;
export const cost = (n: number | undefined, estimated: boolean) =>
  n === undefined ? 'not given' : `${estimated ? 'about ' : ''}${usd(n)}`;

const startOfDay = (ts: number) => new Date(ts).setHours(0, 0, 0, 0);

export function dayName(ts: number, now = Date.now()): string {
  const days = Math.round((startOfDay(now) - startOfDay(ts)) / 86_400_000);
  if (days === 0) return 'Today';
  if (days === 1) return 'Yesterday';
  return new Date(ts)
    .toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' })
    .replace(',', '');
}

export const clock = (ts: number) =>
  new Date(ts).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });

export const profileName = (profiles: Profile[], id: string, harness: Harness) =>
  profiles.find((p) => p.id === id)?.name ?? HARNESS_NAMES[harness];
