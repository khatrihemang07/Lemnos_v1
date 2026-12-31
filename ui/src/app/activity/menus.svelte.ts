import type { Client, MenuItem } from '../lib/contract';

export type OpenMenu = { items: MenuItem[]; x: number; y: number; keyboard: boolean };

/** The system menu where the app has one, else the drawn one. */
export function menus(client: () => Client) {
  let open = $state<OpenMenu | null>(null);
  return {
    get open() {
      return open;
    },
    close() {
      open = null;
    },
    show(items: MenuItem[], x: number, y: number, keyboard = false) {
      const c = client();
      if (c.contextMenu) c.contextMenu(items, { x, y });
      else open = { items, x, y, keyboard };
    },
  };
}

/** Where a menu opens for an event: at the pointer, or beside the thing when a key asked. */
export function pointOf(e: MouseEvent, el: Element) {
  if (e.clientX || e.clientY) return { x: e.clientX, y: e.clientY, keyboard: false };
  const r = el.getBoundingClientRect();
  return { x: r.left + 24, y: r.top + r.height / 2, keyboard: true };
}
