// Every state and time in plain words.
import type { ChatRow, ChatState, Harness, Profile } from './contract';

export const HARNESS: Record<Harness, string> = {
  claude: 'Claude',
  codex: 'Codex',
  commandCode: 'Command Code',
  address: 'Own AI',
};
export const COLOR: Record<Harness, string> = {
  claude: 'var(--claude)',
  codex: 'var(--codex)',
  commandCode: 'var(--command)',
  address: 'var(--address)',
};

/** How long something took: in chats to the second, with `exact` as Activity shows it. */
export function duration(ms: number, exact = false): string {
  if (ms < 1000) return exact ? `${Math.max(1, Math.round(ms))} ms` : 'Under 1 s';
  if (exact && ms < 59_500) return `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)} s`;
  const s = exact ? Math.round(ms / 1000) : Math.floor(ms / 1000);
  if (s < 60) return `${s} s`;
  return `${Math.floor(s / 60)} min${s % 60 ? ` ${s % 60} s` : ''}`;
}

/** How long something still going has taken: it counts from a second on. */
export const counting = (ms: number): string => duration(Math.max(1000, ms));

export const clock = (at: number): string =>
  new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });

export function when(at: number, now: number): string {
  if (now - at < 60_000) return 'Now';
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  const days = Math.ceil((midnight - at) / 86_400_000);
  if (at >= midnight) return clock(at);
  if (days <= 1) return 'Yesterday';
  const date = new Date(at);
  return days < 7
    ? date.toLocaleDateString('en-GB', { weekday: 'long' })
    : date.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
}

export type Tone = 'need' | 'good' | 'work' | '';
export type Status = { text: string; tone: Tone };

const STATE: Record<Exclude<ChatState, 'idle' | 'working' | 'waiting'>, Status> = {
  queued: { text: 'Waiting for a free place', tone: '' },
  limited: { text: 'Paused, needs another AI', tone: 'need' },
  failed: { text: 'Did not finish', tone: 'need' },
  stopped: { text: 'Stopped', tone: '' },
  interrupted: { text: 'Interrupted', tone: 'need' },
};

/** `away`: what is held may have moved on, so nothing is said to be going on now. */
export function status(chat: ChatRow, away = false): Status {
  if (chat.asks) return { text: away ? 'It had a question' : 'It has a question', tone: 'need' };
  if (away && chat.state === 'working') return { text: 'Was working', tone: '' };
  if (away && chat.state === 'queued') return { text: 'Was waiting for a free place', tone: '' };
  if (chat.state === 'working') return { text: chat.step || 'Working', tone: 'work' };
  if (chat.state === 'waiting')
    return {
      text: chat.resetsAt ? `Waiting until ${clock(chat.resetsAt)}` : 'Waiting for the limit',
      tone: '',
    };
  if (chat.state !== 'idle') return STATE[chat.state];
  return chat.unread ? { text: 'Ready to read', tone: 'good' } : { text: 'Done', tone: '' };
}

/** The short word after the AI in a chat's header. */
export function headerState(chat: ChatRow, away = false): string {
  if (chat.asks) return status(chat, away).text;
  if (away && (chat.state === 'working' || chat.state === 'queued')) return status(chat, true).text;
  if (chat.state === 'working') return 'Working';
  if (chat.state === 'idle') return chat.unread ? 'New result' : 'Done';
  if (chat.state === 'limited') return 'Needs you';
  return status(chat).text;
}

export type Groups = { needs: ChatRow[]; working: ChatRow[]; rest: ChatRow[] };

export function groups(rows: ChatRow[]): Groups {
  const sorted = rows
    .filter((r) => !r.archived)
    .sort((a, b) => Number(b.pinned) - Number(a.pinned));
  // One that asks you something waits for you, though its run goes on.
  const working = sorted.filter((r) => !r.asks && (r.state === 'working' || r.state === 'queued'));
  const needs = sorted.filter(
    (r) =>
      !working.includes(r) &&
      (!!r.asks || r.unread || ['limited', 'waiting', 'failed', 'interrupted'].includes(r.state)),
  );
  return { needs, working, rest: sorted.filter((r) => !working.includes(r) && !needs.includes(r)) };
}

export const steps = (n: number): string => `${n} ${n === 1 ? 'step' : 'steps'}`;

/** The name of a button that carries the dot or the count of what needs you. */
export const needing = (title: string, n: number): string =>
  n ? `${title}, ${n} ${n === 1 ? 'needs' : 'need'} you` : title;

const NUMBERS = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine'];
const count = (n: number): string => NUMBERS[n] ?? String(n);

export function headline(
  rows: ChatRow[],
  away: boolean,
  short = false,
): { lead: string; need: string; calm: string } {
  if (away) return { lead: 'Your Mac is away.', need: '', calm: '' };
  const g = groups(rows);
  const working = g.working.filter((r) => r.state === 'working').length;
  const needs = g.needs.length;
  const say = short ? String : count;
  return {
    lead: working ? `${say(working)} working.` : short ? 'All quiet.' : 'Nothing is running.',
    need: needs ? `${say(needs)} ${needs > 1 ? 'need' : 'needs'} you.` : '',
    calm: needs || short ? '' : 'Nothing needs you.',
  };
}

export const plain = (text: string): string =>
  text
    .replace(/```[\s\S]*?(```|$)/g, ' ')
    // A table is read as its cells, without the lines that draw it.
    .replace(/\|(?:\s*:?-+:?\s*\|)+/g, ' ')
    .replace(
      /^\s*\|.*$/gm,
      (row) =>
        `${row
          .split('|')
          .map((c) => c.trim())
          .filter(Boolean)
          .join(', ')}. `,
    )
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*`]|^#+ |^- /gm, '')
    .replace(/\s+/g, ' ')
    .trim();

export const firstSentence = (text: string): string => plain(text).split(/(?<=[.?!])\s/)[0] ?? '';

/** A removed profile is named after its harness. */
export const profileName = (profiles: Profile[], id: string, harness?: Harness): string =>
  profiles.find((p) => p.id === id)?.name ?? (harness ? HARNESS[harness] : id);

/** Keys such as Ctrl+S leave control characters, which no line is to keep. */
export const clean = (text: string): string =>
  // biome-ignore lint/suspicious/noControlCharactersInRegex: they are what is taken out.
  text.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f\uf700-\uf8ff]/g, '');

/** A folder's name, short enough to stand beside the AI. */
export const shortFolder = (path: string): string =>
  path.length <= 20 ? path : `…/${path.split('/').filter(Boolean).at(-1) ?? path}`;
