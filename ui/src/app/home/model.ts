// The words of one Home row and of its opened part, the same for both layouts.

import type { ChatRow, ChatView } from '../lib/contract';
import { findLast } from '../lib/last';
import { clock, counting, firstSentence, type Status, status, when } from '../lib/words';

export function rowWords(c: ChatRow, now: number, away = false): Status & { when: string } {
  const live = !away && c.state === 'working' && c.began !== undefined;
  return { ...status(c, away), when: live ? counting(now - c.began!) : when(c.at, now) };
}

export function detail(c: ChatRow, view?: ChatView): string {
  if (c.state === 'working' || c.state === 'queued')
    return findLast(view?.messages, (m) => m.from === 'user')?.text ?? c.latest;
  if (c.state === 'waiting' && c.resetsAt)
    return `${c.reason ?? ''} It will try again at ${clock(c.resetsAt)}.`.trim();
  if (c.state !== 'idle' && c.reason) return `${firstSentence(c.latest)} ${c.reason}`.trim();
  return firstSentence(c.latest);
}
