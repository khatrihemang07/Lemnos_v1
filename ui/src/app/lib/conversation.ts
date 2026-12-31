// A chat's view as the turns a screen draws, and how a newer part is added to what is held.

import type { ChatView, FileChange, Message, RunRow, Step } from './contract';
import { findLast, findLastIndex } from './last';

const byId = <T extends { id: string }>(old: T[], next: T[]): T[] => {
  const map = new Map(old.map((x) => [x.id, x]));
  for (const x of next) map.set(x.id, x);
  return [...map.values()];
};

/** What changed since `old.rev`, or a whole newer reading, added to what is held. */
export function merge(old: ChatView, next: ChatView, whole = false): ChatView {
  // An older copy, such as one saved, never replaces what is newer.
  if (next.rev < old.rev) return old;
  // A whole reading that does not reach what is held leaves a gap that paging, which goes back
  // from the first one held, could never fill: what is held is read again instead.
  const gap = <T extends { id: string }>(had: T[], read: T[], more: boolean) => {
    const held = new Set(had.map((x) => x.id));
    return whole && more && read.length > 0 && !read.some((x) => held.has(x.id));
  };
  const steps = gap(old.steps, next.steps, next.older);
  const messages = gap(old.messages, next.messages, next.olderMessages);
  return {
    chat: next.chat,
    // Only the answer's own `rev`: a step's may run ahead of what was answered.
    rev: next.rev,
    messages: byId(messages ? [] : old.messages, next.messages).sort((a, b) => a.at - b.at),
    runs: byId(old.runs, next.runs).sort((a, b) => a.began - b.began),
    steps: byId(steps ? [] : old.steps, next.steps).sort((a, b) => a.began - b.began),
    // A part since a `rev` says nothing of what is earlier; a whole reading may, but cannot
    // make missing what has been read already.
    older: steps || (whole ? old.older && next.older : old.older),
    olderMessages:
      messages || (whole ? old.olderMessages && next.olderMessages : old.olderMessages),
    more: next.more,
  };
}

/** A page of earlier messages or steps. It carries no `rev`, and only one of the two. */
export function earlier(old: ChatView, page: ChatView, of: 'steps' | 'messages'): ChatView {
  return {
    ...old,
    // The page first, so that what was said at the same moment stays in order.
    messages: byId(page.messages, old.messages).sort((a, b) => a.at - b.at),
    runs: byId(page.runs, old.runs).sort((a, b) => a.began - b.began),
    steps: byId(page.steps, old.steps).sort((a, b) => a.began - b.began),
    older: of === 'steps' ? page.older : old.older,
    olderMessages: of === 'messages' ? page.olderMessages : old.olderMessages,
  };
}

export type Turn = {
  key: string;
  message?: Message;
  run?: RunRow;
  steps: Step[];
  files: FileChange[];
  /** Above the first of a run the tool began by itself: what woke it. */
  why?: string;
  /** The work up to a message sent in the middle of it: the rest follows that message. */
  part?: boolean;
};

/** The files the harness named: what its steps reported, then any the run lists besides. */
export function reported(steps: Step[], run?: RunRow): FileChange[] {
  const files = new Map<string, FileChange>();
  for (const step of steps)
    for (const file of step.files ?? []) {
      const held = files.get(file.path);
      if (!held) files.set(file.path, { ...file });
      else {
        if (file.added !== undefined) held.added = (held.added ?? 0) + file.added;
        if (file.removed !== undefined) held.removed = (held.removed ?? 0) + file.removed;
        if (file.diff) held.diff = held.diff ? `${held.diff}\n${file.diff}` : file.diff;
      }
    }
  for (const path of run?.files ?? []) if (!files.has(path)) files.set(path, { path });
  return [...files.values()];
}

/** Where a message stands: where it was taken up, not only when it was said. */
function place(message: Message, runs: RunRow[]): number {
  if (message.from !== 'user') return message.at;
  const taken = runs.find((r) => r.id === message.run);
  // Taken up by a run that began later: there. By one already at work: where it was said.
  if (taken) return Math.max(message.at, taken.began);
  // Not taken in by the run it was said during: after that run.
  const during = runs.find((r) => r.began < message.at && (r.ended ?? Infinity) > message.at);
  return during ? (during.ended ?? Number.MAX_SAFE_INTEGER) + 0.5 : message.at;
}

export function turns(view: ChatView): Turn[] {
  type Placed = Turn & { at: number };
  const list: Placed[] = view.messages
    .map((message) => ({
      key: message.id,
      message,
      steps: [],
      files: [],
      at: place(message, view.runs),
    }))
    .sort((a, b) => a.at - b.at);
  for (const run of view.runs) {
    const steps = view.steps.filter((s) => s.run === run.id).sort((a, b) => a.began - b.began);
    const files = reported(steps, run);
    // What was said while it worked and given to it cuts its steps in two.
    const cuts = list.filter(
      (t) => t.message?.from === 'user' && t.message.run === run.id && t.message.at > run.began,
    );
    let from = -Infinity;
    let before = 0;
    for (let i = 0; i <= cuts.length; i++) {
      const cut = cuts[i];
      const to = cut?.at ?? Infinity;
      const mine = steps.filter((s) => s.began >= from && s.began < to);
      const answer = findLast(
        list,
        (t) =>
          t.message?.from === 'ai' &&
          t.message.run === run.id &&
          t.at >= from &&
          (t.at < to || !cuts.length),
      );
      // Every step held may not be all there were: the last part counts the rest.
      const full = {
        run: cut
          ? { ...run, steps: mine.length, usage: undefined, ended: undefined, blocked: 0 }
          : before
            ? { ...run, steps: Math.max(mine.length, run.steps - before) }
            : run,
        steps: mine,
        files: cut ? [] : files,
        ...(cut ? { part: true } : {}),
      };
      if (answer) Object.assign(answer, full);
      else if (!cut || mine.length) {
        // No words yet: after the last thing said before it began, or before what cuts it.
        const at = cut
          ? list.indexOf(cut)
          : from > -Infinity
            ? findLastIndex(list, (t) => t.at <= from) + 1
            : findLastIndex(
                list,
                (t) => (t.message?.at === undefined ? t.run!.began : t.at) <= run.began,
              ) + 1;
        list.splice(at, 0, {
          key: cut ? `${run.id}-${cut.key}` : run.id,
          at: cut ? cut.at : Math.max(run.began, from),
          ...full,
        });
      }
      before += mine.length;
      from = to;
    }
  }
  for (const run of view.runs) {
    if (!run.why) continue;
    const first = list.find((t) =>
      t.message ? t.message.from === 'ai' && t.message.run === run.id : t.run?.id === run.id,
    );
    if (first) first.why = run.why;
  }
  return list.map(({ at: _, ...turn }) => turn);
}

/** The working step that began first, saying how many others work beside it. */
export function liveStep(steps: Step[]): { step: Step; label: string } | undefined {
  const working = steps.filter((s) => s.state === 'working').sort((a, b) => a.began - b.began);
  const [step] = working;
  if (!step) return undefined;
  const others = working.length - 1;
  return { step, label: others ? `${step.label}, and ${others} more` : step.label };
}
