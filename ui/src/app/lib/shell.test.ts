import { describe, expect, it, vi } from 'vitest';
import { FakeClient } from '../fake/fake';
import type { MenuItem } from './contract';
import { type Prefs, Shell } from './shell.svelte';

const prefs = { settings: { askBeforeStop: false }, set: async () => {} } as unknown as Prefs;
const REFUSED = 'Not now.';

async function refusing() {
  localStorage.clear();
  const client = new FakeClient('home', 'browser');
  const shell = new Shell(client, false, prefs);
  await shell.store.refresh();
  const act = vi.spyOn(client, 'act').mockRejectedValue(new Error(REFUSED));
  return { shell, act };
}
const pick = (items: MenuItem[], label: string): Exclude<MenuItem, '-'> | undefined => {
  for (const i of items) {
    if (i === '-') continue;
    if (i.label === label) return i;
    const found = i.sub && pick(i.sub, label);
    if (found) return found;
  }
  return undefined;
};
const settled = () => new Promise((r) => setTimeout(r, 20));

describe('an act that is refused', () => {
  it('is not reported as given', async () => {
    const { shell, act } = await refusing();
    const row = shell.store.rows.find((r) => r.state === 'limited')!;
    await shell.give(row.id);
    expect(act).toHaveBeenCalled();
    expect(shell.toast?.text).toBe(REFUSED);
  });

  it('is not reported as stopped', async () => {
    const { shell } = await refusing();
    const row = shell.store.rows.find((r) => r.state !== 'working')!;
    shell.stop(row.id);
    await settled();
    expect(shell.toast?.text).toBe(REFUSED);
  });

  it('is not reported as archived or given from the menu', async () => {
    const { shell } = await refusing();
    const row = shell.store.rows.find((r) => r.state === 'idle')!;
    shell.openId = row.id;
    pick(shell.items(row, true), 'Archive')!.run!();
    await settled();
    expect(shell.toast?.text).toBe(REFUSED);
    expect(shell.openId).toBe(row.id);
    const to = pick(shell.items(row, true), 'Continue with')!.sub!.at(-1) as Exclude<MenuItem, '-'>;
    (to.sub![0] as Exclude<MenuItem, '-'>).run!();
    await settled();
    expect(shell.toast?.text).toBe(REFUSED);
  });
});
