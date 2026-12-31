// Right click (or long press) on any item gives its actions. Text fields keep the system's own.
import type { MenuItem } from '../lib/contract';
import { turns } from '../lib/conversation';
import type { Place, Shell } from '../lib/shell.svelte';
import { PLACES } from '../lib/shell.svelte';
import { plain } from '../lib/words';

const OWN = 'input, textarea, [contenteditable=true]';

/**
 * macOS WebKit selects the word under a right click before it asks for the menu. Only what was
 * selected when the button went down is the user's, so that is put back first. Text fields and
 * dialogs keep the word, for the system's own menu.
 */
export function keepSelection(win: Window): () => void {
  let held: Range | null | undefined;
  const press = (e: PointerEvent) => {
    const right = e.button === 2 || (e.button === 0 && e.ctrlKey);
    const now = win.getSelection();
    held = !right ? undefined : now?.rangeCount ? now.getRangeAt(0).cloneRange() : null;
  };
  const key = () => {
    held = undefined;
  };
  const menu = (e: Event) => {
    const before = held;
    held = undefined;
    if (before === undefined || (e.target as Element).closest(`${OWN}, [role=dialog]`)) return;
    win.getSelection()?.removeAllRanges();
    if (before) win.getSelection()?.addRange(before);
  };
  const listeners: [string, (e: never) => void][] = [
    ['pointerdown', press],
    ['keydown', key],
    ['contextmenu', menu],
  ];
  for (const [type, run] of listeners) win.addEventListener(type, run as EventListener, true);
  return () => {
    for (const [type, run] of listeners) win.removeEventListener(type, run as EventListener, true);
  };
}

const words = () => String(getSelection() ?? '').trim();

/** Where the selected words are, for the keyboard's menu key, whose own target is the page. */
export function selectionHolder(): Element | null {
  if (!words()) return null;
  const node = getSelection()!.getRangeAt(0).startContainer;
  return node instanceof Element ? node : node.parentElement;
}

/** The selection's actions, then those of what it was asked on. */
export function itemsFor(
  shell: Shell,
  target: Element,
): { items: MenuItem[]; title: string } | null {
  if (target.closest(`${OWN}, .mn`)) return null;
  const ask = (text: string) => {
    if (shell.place !== 'chat') shell.fresh();
    const key = shell.openId ?? 'new';
    const held = shell.store.drafts[key];
    shell.store.draft(key, held ? `${held}\n${text}` : text);
  };
  const about = (t: string) => `About "${plain(t).slice(0, 80)}": `;
  const sel = words();
  const own = itemOf(shell, target, ask, about);
  if (!sel || !getSelection()!.getRangeAt(0).intersectsNode(target))
    return own ?? general(shell, target);
  const picked: MenuItem[] = [
    { label: 'Copy', key: '⌘C', run: () => shell.copy(sel) },
    { label: 'Ask about this', off: shell.away, run: () => ask(about(sel)) },
  ];
  return { items: own ? [...picked, '-' as const, ...own.items] : picked, title: own?.title ?? '' };
}

const only = (items: MenuItem[], title = '') => ({ items, title });

/** What the thing under the pointer offers. */
function itemOf(
  shell: Shell,
  target: Element,
  ask: (text: string) => void,
  about: (text: string) => string,
): { items: MenuItem[]; title: string } | null {
  if (target.closest('[role=dialog]')) return null;
  // A phone has no hover: a long press on a link is where its address is read.
  const link = shell.phone ? target.closest<HTMLAnchorElement>('.md a') : null;
  if (link)
    return only(
      [
        { label: link.href, run: () => link.click() },
        { label: 'Copy address', run: () => shell.copy(link.href) },
      ],
      'Link',
    );
  const dock = target.closest<HTMLElement>('[data-dock]');
  if (dock) {
    const id = dock.dataset.dock as Place;
    return only([
      {
        label: 'Open',
        key: `${shell.goKey}${PLACES.findIndex((p) => p[0] === id) + 1}`,
        run: () => shell.go(id),
      },
    ]);
  }
  const who = target.closest<HTMLElement>('[data-who]');
  if (who) return only(shell.profileItems(who.dataset.who as 'home' | 'chat'), 'Profile and model');
  const row = shell.store.row(target.closest<HTMLElement>('[data-chat]')?.dataset.chat);
  if (row) {
    if (shell.place === 'home') shell.sel = row.id;
    return only(shell.items(row), row.title);
  }
  const code = target.closest<HTMLElement>('[data-code]');
  if (code) return only([{ label: 'Copy code', run: () => shell.copy(code.dataset.code!) }]);
  const file = target.closest<HTMLElement>('[data-file]');
  if (file) {
    const path = file.dataset.file!;
    return only(
      [
        ...(file.dataset.diff
          ? [
              {
                label:
                  file.getAttribute('aria-pressed') === 'true'
                    ? 'Hide the change'
                    : 'See the change',
                run: () => file.click(),
              },
            ]
          : []),
        { label: 'Copy name', run: () => shell.copy(path.split('/').pop()!) },
        { label: 'Copy path', run: () => shell.copy(path) },
      ],
      path,
    );
  }
  const key = target.closest<HTMLElement>('[data-turn]')?.dataset.turn;
  const view = shell.openId ? shell.store.views[shell.openId] : undefined;
  const turn = key && view ? turns(view).find((t) => t.key === key) : undefined;
  if (turn) {
    const items: MenuItem[] = [];
    const text = turn.message?.text;
    if (text)
      items.push(
        { label: 'Copy message', run: () => shell.copy(text) },
        { label: 'Reply to this', off: shell.away, run: () => ask(about(text)) },
      );
    if (turn.steps.length)
      items.push({
        label: 'See what it did',
        run: () => {
          shell.did = turn.run!.id;
          if (shell.phone || !shell.wide) shell.didSheet = true;
          else if (shell.nodid) shell.toggleDid();
        },
      });
    if (items.length) return only(items);
  }
  const head = shell.store.row(target.closest<HTMLElement>('[data-head]')?.dataset.head);
  return head ? only(shell.items(head), head.title) : null;
}

/** The page's own, where nothing else was asked. */
function general(shell: Shell, target: Element): { items: MenuItem[]; title: string } | null {
  if (shell.phone || target.closest('[role=dialog]')) return null;
  return only([
    { label: 'New chat', off: shell.away, key: '⌥T', run: () => shell.fresh() },
    {
      label: shell.theme() === 'dark' ? 'Light theme' : 'Dark theme',
      key: '⌥D',
      run: () => shell.toggleTheme(),
    },
  ]);
}
