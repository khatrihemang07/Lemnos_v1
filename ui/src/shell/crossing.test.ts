/** Readings that cross each other: what is open, and what has not been read. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { createClient } from '../lib/client/client';
import { fakeEngine } from '../test/fake-engine';
import { type Thread, thread } from '../test/fake-post';
import { testModules as registry } from '../test/modules';
import { places, renderApp } from '../test/render';
import { App } from './store.svelte';

const later = (ms = 30) => new Promise((r) => setTimeout(r, ms));
type Engine = ReturnType<typeof fakeEngine>;

describe('a change that arrives while a view is read', () => {
  it('still reads the open item again', async () => {
    const threads = [thread('m1', 'Ada Vale', 'Lunch on Friday?')];
    const engine = fakeEngine({ post: { threads } });
    const { user } = await renderApp({}, 1440, engine);
    await user.click(within(places()).getByRole('button', { name: /^Post/ }));
    await user.click(await screen.findByRole('button', { name: 'Search' }));
    const field = await screen.findByRole('searchbox', { name: 'Search post' });
    await user.type(field, 'Lunch');
    const found = await screen.findByRole('region', { name: 'Found' });
    await user.click(within(found).getByRole('button', { name: /Ada Vale/ }));
    await screen.findAllByText('Hello, this is Ada Vale.');
    await later(300);

    const held = engine.post.query('conversation', { id: 'm1' }) as Thread;
    held.text = 'Make it half past one.';
    const release = engine.hold('home');
    engine.changed(['post']);
    await later();
    // The search moves on while that reading is out: a view of Post is read by itself.
    await user.type(field, ' on');
    await later(300);
    release();
    await waitFor(() =>
      expect(screen.getAllByText('Make it half past one.').length).toBeGreaterThan(0),
    );
  });
});

describe('a view of a module not read yet, asked for while it is being read', () => {
  /** The first screen is up, and Post and Ledger are being read. */
  async function reading() {
    const engine = fakeEngine();
    const release = engine.hold('module_query');
    const app = new App(createClient(engine.transport), registry);
    app.start();
    await waitFor(() => expect(app.pending('post')).toBe(true));
    return { engine, app, release };
  }

  it.each([
    ['is refused', (engine: Engine) => engine.refuse('module_query', 'Not now.')],
    ['does not reach the engine', (engine: Engine) => engine.drop()],
  ])('ends in what can be said when it %s', async (_, fail) => {
    const { engine, app, release } = await reading();
    fail(engine);
    app.setView('post', { place: 'unread' });
    await later();
    engine.recover();
    release();
    await later();
    expect(app.pending('post')).toBe(false);
    expect('post' in app.data || 'post' in app.broken || app.unsaved('post')).toBe(true);
  });
});

describe('the modules after the first screen', () => {
  /** Post's first answer is held; the rest are not. */
  async function slowMail() {
    const engine = fakeEngine();
    const release = engine.hold('module_query');
    const app = new App(createClient(engine.transport), registry);
    app.start();
    await waitFor(() => expect(app.pending('post')).toBe(true));
    return { engine, app, release };
  }
  const queries = (engine: Engine, from: number) =>
    engine.calls
      .slice(from)
      .filter((c) => c.method === 'module_query')
      .map((c) => (c.params as { module: string }).module);

  it('land each as it arrives, not waiting for the slowest', async () => {
    const { app, release } = await slowMail();
    await waitFor(() => expect(app.pending('ledger')).toBe(false));
    expect('ledger' in app.data).toBe(true);
    expect(app.pending('post')).toBe(true);
    release();
    await waitFor(() => expect(app.pending('post')).toBe(false));
  });

  it('never put an older answer over a newer one', async () => {
    const { engine, app, release } = await slowMail();
    engine.post.act('archive', { id: 'm1' });
    engine.changed(['post']);
    await waitFor(() => expect(app.pending('post')).toBe(false));
    const shown = JSON.stringify(app.data.post);
    expect(shown).not.toContain('Lunch on Friday?');
    release();
    await later(60);
    expect(JSON.stringify(app.data.post)).toBe(shown);
  });

  it('read first the one that has been gone to', async () => {
    const { engine, app, release } = await slowMail();
    const from = engine.calls.length;
    await app.go('ledger');
    await waitFor(() => expect(queries(engine, from).length).toBeGreaterThan(0));
    expect(queries(engine, from)[0]).toBe('ledger');
    release();
  });
});
