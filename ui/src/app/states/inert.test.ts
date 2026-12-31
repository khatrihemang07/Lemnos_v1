// Under a full page or a sheet nothing can be reached, by finger, keys or a screen reader.
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createClient } from '../../lib/client/client';
import { fakeTransport } from '../fake/transport';
import Root from '../Root.svelte';

beforeAll(() => {
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
});

const covered = (el: Element) => !!el.closest('[inert]');
const home = () => document.querySelector('.askline')!;
const nav = () => screen.getByRole('navigation', { name: 'Places' });

describe('a phone’s full pages and sheets', () => {
  it('cover Home and the bottom bar, and give them back', async () => {
    const fake = fakeTransport({
      mode: 'quiet',
      device: { platform: 'android', role: 'companion', engineName: 'Mac' },
    });
    render(Root, { client: createClient(fake.transport) });
    await screen.findByText('Notes from the talk');
    await fireEvent.click(screen.getByRole('button', { name: /Find or ask anything/ }));
    await screen.findByRole('textbox', { name: 'Message' });
    expect([covered(home()), covered(nav())]).toEqual([true, true]);
    await fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    await vi.waitFor(() => expect([covered(home()), covered(nav())]).toEqual([false, false]));
    await fireEvent.click(screen.getByRole('button', { name: /Notes from the talk/ }));
    await fireEvent.click(await screen.findByRole('button', { name: 'More actions' }));
    const sheet = await screen.findByRole('dialog');
    const box = document.querySelector('.page textarea')!;
    expect([covered(box), covered(sheet), covered(home())]).toEqual([true, false, true]);
    await fireEvent.keyDown(window, { key: 'Escape' });
    await vi.waitFor(() => expect(covered(box)).toBe(false));
    expect(covered(home())).toBe(true);
  });
});
