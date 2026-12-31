import { busy, canClose } from '../lib/actions';
import type { Command } from '../lib/commands';
import type { Place, Shell } from '../lib/shell.svelte';
import { HARNESS, status } from '../lib/words';

export function commands(shell: Shell, places: [Place, string, number][]): Command[] {
  const chat = shell.chat;
  const away = shell.away;
  const list: (Command | false)[] = [
    ...places.map(([id, title, n]) => ({
      id: `go-${id}`,
      group: 'Go to' as const,
      title,
      key: `${shell.goKey}${n}`,
      words: `go open ${title}`,
      run: () => shell.go(id),
    })),
    !away && {
      id: 'new',
      group: 'Do',
      title: 'New chat',
      key: '⌥T',
      words: 'new task start ask',
      run: () => shell.fresh(),
    },
    !away &&
      shell.place === 'chat' &&
      !!chat &&
      busy(chat) && {
        id: 'stop',
        group: 'Do',
        title: 'Stop this chat',
        hint: chat.title,
        key: '⌥.',
        words: 'stop cancel halt',
        run: () => shell.stop(chat.id),
      },
    !away &&
      shell.place === 'chat' &&
      !!chat &&
      canClose(chat) && {
        id: 'close',
        group: 'Do',
        title: `Close ${HARNESS[chat.harness]}`,
        hint: 'Frees memory',
        words: 'close open tool memory quit',
        run: () => void shell.closeTool(chat.id),
      },
    !away &&
      shell.store.rows.some(busy) && {
        id: 'stopall',
        group: 'Do',
        title: 'Stop everything',
        words: 'stop all cancel',
        run: () => shell.stopAll(),
      },
    shell.store.rows.length > 0 && {
      id: 'next',
      group: 'Do',
      title: 'Next chat',
      key: '⌥J',
      words: 'next down',
      run: () => step(shell, 1),
    },
    shell.store.rows.length > 0 && {
      id: 'prev',
      group: 'Do',
      title: 'Previous chat',
      key: '⌥K',
      words: 'previous up back',
      run: () => step(shell, -1),
    },
    shell.place === 'chat' && {
      id: 'list',
      group: 'Do',
      title: shell.nolist ? 'Show chats' : 'Hide chats',
      key: '⌘B',
      words: 'sidebar list',
      run: () => shell.toggleList(),
    },
    shell.place === 'chat' &&
      !!chat &&
      !shell.phone && {
        id: 'did',
        group: 'Do',
        title: (shell.wide ? !shell.nodid : shell.didSheet)
          ? 'Hide What it did'
          : 'Show What it did',
        key: '⌥⌘B',
        words: 'steps panel right sidebar',
        run: () => shell.toggleDid(),
      },
    {
      id: 'theme',
      group: 'Do',
      title: shell.theme() === 'dark' ? 'Light theme' : 'Dark theme',
      key: '⌥D',
      words: 'theme dark light appearance night',
      run: () => shell.toggleTheme(),
    },
    ...shell.store.rows.map((c) => ({
      id: `chat-${c.id}`,
      group: 'Chats' as const,
      title: c.title,
      hint: c.state === 'idle' && !c.unread ? HARNESS[c.harness] : status(c).text,
      words: `chat ${HARNESS[c.harness]}`,
      run: () => shell.open(c.id),
    })),
  ];
  return list.filter((x): x is Command => !!x);
}

export function step(shell: Shell, by: number): void {
  const rows = shell.store.rows;
  if (!rows.length) return;
  const at = Math.max(
    0,
    rows.findIndex((c) => c.id === shell.openId),
  );
  shell.open(rows[(at + by + rows.length) % rows.length]!.id);
}
