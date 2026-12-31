// A profile's models on the AI page: none, a few side by side, or one button that opens a list.
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { fakeClient } from '../activity/fake';
import { fakeEngine } from './fake';
import Settings from './Settings.svelte';

const ids = (n: number) =>
  Array.from({ length: n }, (_, i) => `maker/Model-${i + 1}-${'long'.repeat(i % 3)}`);

async function open(models: string[]) {
  const fake = fakeEngine();
  const call = fake.engine.call.bind(fake.engine);
  const saved: unknown[] = [];
  fake.engine.call = (async (method: never, params: never) => {
    if (method === 'ai_connection_save') saved.push(params);
    const answer = await call(method, params);
    const view = answer as { connections?: { id: string; models: string[] }[] };
    for (const c of view?.connections ?? []) if (c.id === 'codex') c.models = models;
    return answer;
  }) as typeof fake.engine.call;
  render(Settings, { client: fakeClient().client, engine: fake.engine, phone: false });
  await fireEvent.click(await screen.findByRole('button', { name: /^AI/ }));
  await screen.findByRole('button', { name: 'Test Codex' });
  return { saved, row: document.querySelector<HTMLElement>('[data-prof="codex"]')! };
}

describe('a profile’s models', () => {
  it.each([0, 1, 4])('are side by side when there are %i', async (n) => {
    const { row } = await open(ids(n));
    expect(within(row).queryAllByRole('radio')).toHaveLength(n ? n + 1 : 0);
    expect(within(row).queryByRole('button', { name: /Default model/ })).toBeNull();
  });
  it('can go back to the tool’s own default', async () => {
    const { row, saved } = await open(ids(2));
    await fireEvent.click(within(row).getAllByRole('radio')[1]!);
    await fireEvent.click(within(row).getByRole('radio', { name: 'Default' }));
    await vi.waitFor(() => expect(saved).toHaveLength(2));
    expect(saved[1]).toMatchObject({ draft: { target: { model: '' } } });
  });
  it.each([5, 40])('are one button and a list to find in when there are %i', async (n) => {
    const { row, saved } = await open(ids(n));
    expect(within(row).queryAllByRole('radio')).toHaveLength(0);
    await fireEvent.click(within(row).getByRole('button', { name: /Default model for Codex/ }));
    const list = await screen.findByRole('dialog', { name: 'Model for Codex' });
    expect(within(list).getAllByRole('button', { name: /^Model-/ })).toHaveLength(n);
    await fireEvent.input(within(list).getByRole('searchbox', { name: 'Find a model' }), {
      target: { value: 'model 5' },
    });
    await fireEvent.click(within(list).getByRole('button', { name: /^Model-5-/ }));
    await vi.waitFor(() => expect(JSON.stringify(saved)).toContain('maker/Model-5-long'));
  });
});

describe('a page read again while an older read is still under way', () => {
  it('keeps what the newer read found, not the older one’s failure', async () => {
    const fake = fakeEngine();
    const call = fake.engine.call.bind(fake.engine);
    let drop = () => {};
    let first = true;
    fake.engine.call = (async (method: never, params: never) => {
      if (method === 'ai_view' && first) {
        first = false;
        await new Promise<void>((_, reject) => {
          drop = () => reject(new Error('lost'));
        });
      }
      return call(method, params);
    }) as typeof fake.engine.call;
    const { client } = fakeClient();
    let changed = () => {};
    client.onChange = (l) => {
      changed = l;
      return () => {};
    };
    render(Settings, { client, engine: fake.engine, phone: false });
    changed();
    await screen.findAllByText(/is the default/);
    drop();
    await new Promise((r) => setTimeout(r, 30));
    expect(screen.queryByText('Could not reach the engine.')).toBeNull();
  });
});
