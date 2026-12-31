// The Mac app's own context menu and folder dialog, through src-tauri.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { MenuItem } from './contract';
import type { Native } from './engine';

/** A menu item as the app takes it: without a label it is a line. */
export type Entry = {
  label?: string;
  id?: number;
  enabled?: boolean;
  checked?: boolean;
  items?: Entry[];
};

export function entries(items: MenuItem[], runs: (() => void)[] = []): Entry[] {
  return items.map((item) => {
    if (item === '-') return {};
    const entry: Entry = { label: item.label, enabled: !item.off };
    if (item.check !== undefined) entry.checked = item.check;
    if (item.sub) entry.items = entries(item.sub, runs);
    else if (item.run) entry.id = runs.push(item.run) - 1;
    return entry;
  });
}

export function macNative(): Native {
  let runs: (() => void)[] = [];
  void listen<number>('context-menu', (heard) => runs[heard.payload]?.());
  return {
    contextMenu(items, at) {
      runs = [];
      void invoke('context_menu', { items: entries(items, runs), x: at.x, y: at.y });
    },
    pickFolder: async () => (await invoke<string | null>('pick_folder')) ?? undefined,
  };
}
