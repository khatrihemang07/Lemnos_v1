// The words of one Home row and of its opened part, the same for both layouts.

import { usd } from '../activity/format';
import type { ChatRow, ChatView } from '../lib/contract';
import { findLast } from '../lib/last';
import { modelName } from '../lib/models';
import { clock, counting, duration, plain, type Status, status, steps, when } from '../lib/words';

export function rowWords(c: ChatRow, now: number, away = false): Status & { when: string } {
  const live = !away && c.state === 'working' && c.began !== undefined;
  return { ...status(c, away), when: live ? counting(now - c.began!) : when(c.at, now) };
}

export type Opened = { ask?: string; reason?: string; answer?: string; facts: string[] };

const bare = (text: string) => text.toLowerCase().replace(/[\s.!?…]+$/, '');

/** What the opened row says below the title: nothing of it twice. */
export function opened(c: ChatRow, view: ChatView | undefined, account: string): Opened {
  const messages = view && [...view.messages].sort((a, b) => a.at - b.at);
  const from = findLast(messages, (m) => m.from === 'user');
  const asked = from ? messages!.indexOf(from) : -1;
  const ask = plain(from?.text ?? '');
  const said = view
    ? findLast(messages!.slice(asked + 1), (m) => m.from === 'ai' && !!m.text)?.text
    : c.latest;
  let answer = plain(said ?? '') || undefined;
  if (answer && bare(answer) === bare(ask)) answer = undefined;
  const busy = c.state === 'working' || c.state === 'queued';
  const reason = c.asks
    ? c.asks.questions[0]?.question
    : c.state === 'waiting' && c.resetsAt
      ? `${c.reason ?? ''} It will try again at ${clock(c.resetsAt)}.`.trim()
      : c.state !== 'idle' && !busy
        ? c.reason
        : undefined;
  const run = view?.runs.at(-1);
  const facts = [account, modelName(c.model ?? '')];
  if (run?.ended) facts.push(duration(run.ended - run.began));
  if (run?.steps) facts.push(steps(run.steps));
  if (run?.usage?.usd !== undefined)
    facts.push(`${run.usage.estimated ? 'about ' : ''}${usd(run.usage.usd)}`);
  return { ask: ask && bare(ask) !== bare(c.title) ? ask : undefined, reason, answer, facts };
}
