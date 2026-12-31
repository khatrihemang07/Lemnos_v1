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

export function turns(view: ChatView): Turn[] {
  const list: Turn[] = view.messages.map((message) => ({
    key: message.id,
    message,
    steps: [],
    files: [],
  }));
  for (const run of view.runs) {
    const steps = view.steps.filter((s) => s.run === run.id);
    const full = { run, steps, files: reported(steps, run) };
    const answer = findLast(list, (t) => t.message?.from === 'ai' && t.message.run === run.id);
    if (answer) Object.assign(answer, full);
    else {
      // No words yet: the run stands after the last thing said before it began.
      const after = findLastIndex(list, (t) => (t.message?.at ?? t.run!.began) <= run.began);
      list.splice(after + 1, 0, { key: run.id, ...full });
    }
  }
  return list;
}

/** A finished answer that is brief and plain is drawn as a bubble. */
export const isShort = (turn: Turn): boolean => {
  const m = turn.message;
  return (
    !!m && m.state === 'done' && !turn.steps.length && m.text.length < 160 && !/\n|```/.test(m.text)
  );
};

/** The working step that began first, saying how many others work beside it. */
export function liveStep(steps: Step[]): { step: Step; label: string } | undefined {
  const working = steps.filter((s) => s.state === 'working').sort((a, b) => a.began - b.began);
  const [step] = working;
  if (!step) return undefined;
  const others = working.length - 1;
  return { step, label: others ? `${step.label}, and ${others} more` : step.label };
}
