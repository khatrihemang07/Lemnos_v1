// One keyboard model on the Mac: up and down move, left and right cross, Return opens,
// Escape goes back.

import { homeList } from '../home/list';
import type { Place, Shell } from '../lib/shell.svelte';
import { groups } from '../lib/words';
import { step } from './commands';

// Every control character but the tab and the line break.
const control = (c: string) => (c < ' ' && c !== '\t' && c !== '\n') || c === '\x7f';
const cleaned = (text: string) => [...text].filter((c) => !control(c)).join('');

export function keyboard(shell: Shell, places: () => [Place, string, number][]) {
  let cmd: ReturnType<typeof setTimeout> | undefined;
  let opt: ReturnType<typeof setTimeout> | undefined;
  const hints = (on: boolean) => document.documentElement.classList.toggle('opt', on);

  const $ = <T extends HTMLElement>(s: string) => document.querySelector<T>(s);
  const all = (s: string) => [...document.querySelectorAll<HTMLElement>(s)];
  const move = (list: HTMLElement[], from: HTMLElement, by: number) => {
    const to = list[Math.max(0, Math.min(list.length - 1, list.indexOf(from) + by))];
    to?.focus();
    to?.scrollIntoView?.({ block: 'nearest' });
  };

  function down(e: KeyboardEvent): void {
    if (e.isComposing || e.defaultPrevented) return;
    const k = e.key;
    if (k === 'Alt') {
      opt ??= setTimeout(() => hints(true), 160);
      return;
    }
    if (k === 'Meta') {
      // In a browser Command's numbers are its own, so holding it promises none.
      if (shell.store.device.kind === 'browser') return;
      cmd ??= setTimeout(() => hints(true), 160);
      return;
    }
    const eat = () => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    const a = document.activeElement as HTMLElement | null;
    const n = /^Digit([1-5])$/.exec(e.code)?.[1];
    if (n && (e.metaKey || e.altKey || e.ctrlKey)) {
      const to = places().find((p) => p[2] === +n);
      if (!to) return;
      eat();
      shell.go(to[0]);
      return;
    }
    const command = e.metaKey || e.ctrlKey;
    if (command && k === ',') {
      eat();
      shell.go('settings');
      return;
    }
    // Where the browser takes Command K for itself, Option and the slash does the same.
    if ((command && k.toLowerCase() === 'k') || (e.altKey && !command && e.code === 'Slash')) {
      eat();
      const open = !shell.palette;
      shell.close();
      shell.palette = open;
      return;
    }
    // By the key itself: with Option a Mac types another letter.
    if (command && e.altKey && e.code === 'KeyB') {
      eat();
      if (shell.place === 'chat') shell.toggleDid();
      return;
    }
    if (command && k.toLowerCase() === 'b') {
      eat();
      if (shell.nolist === false && a?.closest('.listbox'))
        $('textarea[aria-label=Message]')?.focus();
      shell.toggleList();
      return;
    }
    if (shell.menu || shell.picker || shell.ask) return;
    if (k === 'Escape') {
      eat();
      goBack(a);
      return;
    }
    if (shell.palette || shell.didSheet) return;

    const home = shell.place === 'home';
    const chat = home ? shell.store.row(shell.sel) : shell.chat;
    if (e.altKey && !command) {
      const run = {
        KeyT: () => shell.fresh(),
        KeyD: () => shell.toggleTheme(),
        KeyJ: () => step(shell, 1),
        KeyK: () => step(shell, -1),
        KeyW: () => chat && !shell.away && shell.wait(chat.id),
        Period: () =>
          chat &&
          !shell.away &&
          (chat.state === 'working' || chat.state === 'queued') &&
          shell.stop(chat.id),
      }[e.code];
      if (run) {
        eat();
        run();
      }
      return;
    }
    // With words in the line it asks them anew, whichever chat they found.
    if (home && command && k === 'Enter' && shell.find.trim()) {
      eat();
      if (!e.repeat && !shell.away) void shell.send('home', shell.find);
      return;
    }
    if (
      home &&
      command &&
      k === 'Enter' &&
      (chat?.state === 'limited' || chat?.state === 'waiting')
    ) {
      eat();
      if (!shell.away) void shell.give(chat.id);
      return;
    }
    if (command) return;
    const ud = k === 'ArrowDown' ? 1 : k === 'ArrowUp' ? -1 : 0;
    const lr = k === 'ArrowRight' ? 1 : k === 'ArrowLeft' ? -1 : 0;
    if (a?.getAttribute('role') === 'separator') return;

    if (home) {
      const q = $<HTMLInputElement>('[data-find]');
      if (!q) return;
      const buttons = all('[data-row] .a button');
      const at = a ? buttons.indexOf(a) : -1;
      if (ud) {
        eat();
        q.focus();
        const rows = homeList(groups(shell.store.rows), shell.find, shell.away);
        const i = rows.findIndex((r) => r.id === shell.sel) + ud;
        if (i < rows.length) shell.sel = i < 0 ? null : rows[i]!.id;
        return;
      }
      if (at >= 0) {
        if (lr) {
          eat();
          if (at + lr < 0) q.focus();
          else buttons[Math.min(at + lr, buttons.length - 1)]!.focus();
        }
        return;
      }
      if (lr === 1 && a === q && buttons.length && q.selectionStart === q.value.length) {
        eat();
        buttons[0]!.focus();
        return;
      }
      if (k === 'Enter' && (a === q || a === document.body)) {
        eat();
        if (shell.sel && shell.sel !== 'ask') shell.open(shell.sel);
        else if (shell.find.trim() && !shell.away) {
          void shell.send('home', shell.find);
        }
        return;
      }
      // Type anywhere to find or ask.
      if (k.length === 1 && k !== ' ' && a !== q) q.focus();
      return;
    }
    if (shell.place === 'chat') {
      const q = $<HTMLTextAreaElement>('textarea[aria-label=Message]');
      const item = a?.closest<HTMLElement>('.item');
      if (item && ud) {
        eat();
        move(all('.item'), item, ud);
      } else if (item && lr === 1) {
        eat();
        q?.focus();
      } else if (
        (a === q && !q?.value && lr === -1) ||
        (a === document.body && (ud || lr === -1))
      ) {
        eat();
        shell.nolist = false;
        ($('.item[aria-current=true]') ?? $('.item'))?.focus();
      } else if (a === document.body && k.length === 1 && k !== ' ') q?.focus();
    }
  }

  function goBack(a: HTMLElement | null): void {
    if (shell.palette) shell.palette = false;
    else if (shell.didSheet) shell.didSheet = false;
    else if (shell.place === 'home') {
      shell.find = '';
      shell.sel = null;
      $('[data-find]')?.focus();
    } else if (shell.place === 'chat') {
      // Back to the same row on Home.
      shell.sel = shell.openId;
      shell.go('home');
    } else if (!(a instanceof HTMLInputElement && a.type === 'search' && a.value)) shell.go('home');
  }

  const off = () => {
    clearTimeout(cmd);
    clearTimeout(opt);
    cmd = opt = undefined;
    hints(false);
  };
  const up = (e: KeyboardEvent) => {
    if (e.key === 'Meta' || e.key === 'Alt') off();
  };
  // A Control key can put a character nothing draws into a box, as Control S does.
  const clean = (e: Event) => {
    const box = e.target;
    if (!(box instanceof HTMLTextAreaElement || box instanceof HTMLInputElement)) return;
    const all = cleaned(box.value);
    if (all === box.value) return;
    const at = box.selectionStart;
    const kept = at === null ? null : cleaned(box.value.slice(0, at)).length;
    box.value = all;
    if (kept !== null) box.setSelectionRange(kept, kept);
  };
  // Before any box reads what was typed.
  addEventListener('input', clean, true);
  addEventListener('keydown', down);
  addEventListener('keyup', up);
  addEventListener('blur', off);
  return () => {
    off();
    removeEventListener('input', clean, true);
    removeEventListener('keydown', down);
    removeEventListener('keyup', up);
    removeEventListener('blur', off);
  };
}
