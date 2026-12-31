// What can be done with a chat. The Mac's right click, the phone's long press and its menu
// button all read this one list, so the phone has every action the Mac has.

import type { Acts, ChatRow, MenuItem, Profile } from './contract';
import { choices } from './models';
import { clock, HARNESS } from './words';

export type Does = {
  open(id: string): void;
  full?(id: string): void;
  act<N extends keyof Acts>(name: N, input: Acts[N]['input']): void;
  rename(chat: ChatRow): void;
  copy(text: string): void;
  remove(chat: ChatRow): void;
  /** Only the Mac app can hand a chat to the terminal. */
  terminal?(chat: ChatRow): void;
};

export type At = { away: boolean; profiles: Profile[]; shown: boolean };

export const busy = (chat: ChatRow): boolean => chat.state === 'working' || chat.state === 'queued';
export const canCarryOn = (chat: ChatRow): boolean =>
  ['stopped', 'failed', 'interrupted'].includes(chat.state);

/** Its tool is open with nothing to do, so it can be closed. */
export const canClose = (chat: ChatRow): boolean => chat.open && !busy(chat);

/** Claude and Codex, at work and open, take a message in at their next step. */
export const takes = (chat: ChatRow): boolean =>
  chat.state === 'working' && chat.open && (chat.harness === 'claude' || chat.harness === 'codex');

/** Who could take a chat over: a profile of another harness, the default one first. */
export const taker = (chat: ChatRow, profiles: Profile[]): Profile | undefined =>
  [...profiles]
    .sort((a, b) => Number(b.isDefault) - Number(a.isDefault))
    .find((p) => p.harness !== chat.harness);

export function chatItems(chat: ChatRow, at: At, does: Does): MenuItem[] {
  const id = chat.id;
  const items: MenuItem[] = [];
  if (!at.shown) items.push({ label: 'Open', key: '⏎', run: () => does.open(id) });
  if (!at.shown && does.full) items.push({ label: 'Open in full view', run: () => does.full!(id) });
  if (items.length) items.push('-');
  const copy: MenuItem = { label: 'Copy title', run: () => does.copy(chat.title) };
  if (at.away) return [...items, copy];

  const stuck = chat.state === 'limited' || chat.state === 'waiting';
  if (!chat.archived) {
    items.push({
      label: stuck || chat.state === 'failed' ? 'Give it to' : 'Continue with',
      off: busy(chat),
      sub: at.profiles.map((p) => ({
        label: p.name,
        check: p.id === chat.profile,
        off: stuck && p.id === chat.profile,
        sub: choices(p).map(({ id: model, name, full }) => ({
          label: model ? (full ?? name) : `${name}, ${full}`,
          run: () => does.act('giveTo', { chat: id, profile: p.id, model: model || undefined }),
        })),
      })),
    });
    if (busy(chat))
      items.push({ label: 'Stop', key: '⌥.', run: () => does.act('stop', { chat: id }) });
    if (canCarryOn(chat))
      items.push({ label: 'Carry on', run: () => does.act('carryOn', { chat: id }) });
    if (chat.state === 'limited' && chat.resetsAt)
      items.push({
        label: `Wait until ${clock(chat.resetsAt)}`,
        key: '⌥W',
        run: () => does.act('wait', { chat: id }),
      });
    if (chat.state === 'waiting')
      items.push({
        label: 'Cancel the wait',
        key: '⌥W',
        run: () => does.act('cancelWait', { chat: id }),
      });
    items.push('-');
    items.push({
      label: chat.pinned ? 'Unpin' : 'Pin to top',
      run: () => does.act('pin', { chat: id, on: !chat.pinned }),
    });
    items.push({
      label: chat.unread ? 'Mark as read' : 'Mark as unread',
      run: () => does.act('read', { chat: id, on: chat.unread }),
    });
  }
  if (canClose(chat))
    items.push({
      label: `Close ${HARNESS[chat.harness]}`,
      run: () => does.act('close', { chat: id }),
    });
  if (does.terminal && chat.harness !== 'address')
    items.push({ label: 'Continue in terminal', run: () => does.terminal!(chat) });
  items.push({ label: 'Rename', run: () => does.rename(chat) }, copy);
  items.push({
    label: chat.archived ? 'Unarchive' : 'Archive',
    off: busy(chat),
    run: () => does.act('archive', { chat: id, on: !chat.archived }),
  });
  if (chat.archived) items.push({ label: 'Delete', danger: true, run: () => does.remove(chat) });
  return items;
}
