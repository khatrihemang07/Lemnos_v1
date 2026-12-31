// A long chat: only the newest steps at first, the rest when asked for, and cut words read whole.
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createClient } from '../../lib/client/client';
import { fakeTransport, type Options } from '../fake/transport';
import Root from '../Root.svelte';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});

async function into(title: string, options: Options = {}) {
  const fake = fakeTransport({ mode: 'states', ...options });
  render(Root, { client: createClient(fake.transport) });
  await screen.findAllByText(title);
  const row = [...document.querySelectorAll<HTMLElement>('[data-chat]')].find((r) =>
    r.textContent?.includes(title),
  )!;
  await fireEvent.click(row);
  await screen.findByRole('textbox', { name: 'Message' });
  return fake;
}
const queries = (fake: ReturnType<typeof fakeTransport>) =>
  fake.calls
    .filter((c) => c[0] === 'module_query')
    .map((c) => c[1] as { name: string; input: Record<string, unknown> });

describe('a long chat', () => {
  it('reads the earlier steps when all of them are opened, and a cut one whole', async () => {
    const fake = await into('Rebuild the search index');
    expect(queries(fake).some((q) => q.input.before)).toBe(false);
    await fireEvent.click(await screen.findByRole('button', { name: 'See what it did' }));
    const all = await screen.findByRole('dialog', { name: 'What it did' });
    await vi.waitFor(() => expect(all.querySelectorAll('.tl li')).toHaveLength(450), {
      timeout: 5000,
    });
    expect(all.textContent).toContain('450 steps');
    const last = [...all.querySelectorAll('details')].at(-1)!;
    expect(last.textContent).toContain('…');
    last.open = true;
    await fireEvent(last, new Event('toggle'));
    await vi.waitFor(() => expect(queries(fake).some((q) => q.name === 'step')).toBe(true));
    await vi.waitFor(() => expect(last.textContent).not.toContain('…'));
  });
  it('shows a message the tool has not taken as waiting, with Carry on', async () => {
    const fake = await into('Write the weekly summary');
    expect(await screen.findByText('Waiting: not taken up yet')).toBeTruthy();
    expect(screen.getAllByRole('button', { name: 'Carry on' })).toHaveLength(1);
    await fireEvent.click(
      within(document.querySelector('.turns')!).getByRole('button', { name: 'Carry on' }),
    );
    await vi.waitFor(() =>
      expect(fake.calls.some((c) => JSON.stringify(c).includes('carryOn'))).toBe(true),
    );
    await vi.waitFor(() => expect(screen.queryByText('Waiting: not taken up yet')).toBeNull());
  });
});
