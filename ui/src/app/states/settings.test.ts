// The phone's own Settings: its look, kept over a restart, and pairing another device from it.
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { tick } from 'svelte';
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

const PHONE = { platform: 'android', role: 'companion', engineName: 'Mac' } as const;

async function open(section: string, fake = fakeTransport({ mode: 'quiet', device: PHONE })) {
  const view = render(Root, { client: createClient(fake.transport) });
  await screen.findByText('Notes from the talk');
  const places = screen.getByRole('navigation', { name: 'Places' });
  await fireEvent.click(within(places).getByRole('button', { name: /Settings/ }));
  await fireEvent.click(await screen.findByRole('button', { name: new RegExp(`^${section}`) }));
  return { fake, view };
}
const root = () => document.documentElement.dataset;

describe('text size on a phone', () => {
  it('is chosen in its sheet, which stays until the choice has arrived', async () => {
    const { fake, view } = await open('Appearance');
    await fireEvent.click(await screen.findByRole('button', { name: /Text size/ }));
    const large = within(screen.getByRole('dialog')).getByRole('radio', {
      name: 'Large',
    }) as HTMLInputElement;
    // A browser runs what the click queued before it says `change`.
    large.dispatchEvent(new Event('click', { bubbles: true }));
    await tick();
    expect(large.isConnected).toBe(true);
    large.checked = true;
    await fireEvent.change(large);
    await vi.waitFor(() => expect(root().textSize).toBe('large'));
    expect(screen.queryByRole('dialog')).toBeNull();
    view.unmount();
    delete root().textSize;
    render(Root, { client: createClient(fake.transport) });
    await vi.waitFor(() => expect(root().textSize).toBe('large'));
  });
});

describe('pairing another device from the phone', () => {
  it('shows a code, and says paired only for a device that was not there', async () => {
    await open('Devices');
    await fireEvent.click(await screen.findByRole('button', { name: 'Pair a device' }));
    const sheet = await screen.findByRole('dialog', { name: 'Pair a device' });
    expect(await within(sheet).findByText('4821 0937')).toBeTruthy();
    await new Promise((r) => setTimeout(r, 30));
    expect(screen.queryByText(/paired$/)).toBeNull();
    expect(screen.getByRole('dialog', { name: 'Pair a device' })).toBeTruthy();
  });
  it('does so also where this phone is the only device', async () => {
    const fake = fakeTransport({ mode: 'quiet', device: PHONE, only: true });
    await open('Devices', fake);
    await fireEvent.click(await screen.findByRole('button', { name: 'Pair a device' }));
    await screen.findByText('4821 0937');
    expect(screen.queryByText(/paired$/)).toBeNull();
  });
});

describe('Settings while the Mac is away', () => {
  async function awayOn(section: string) {
    const fake = fakeTransport({ mode: 'quiet', device: PHONE });
    render(Root, { client: createClient(fake.transport) });
    await screen.findByText('Notes from the talk');
    fake.state.silent = true;
    fake.tell();
    await screen.findByText('Your Mac is not answering.');
    const places = screen.getByRole('navigation', { name: 'Places' });
    await fireEvent.click(within(places).getByRole('button', { name: /Settings/ }));
    await fireEvent.click(await screen.findByRole('button', { name: new RegExp(`^${section}`) }));
  }
  it.each(['AI', 'Devices', 'Data and privacy'])(
    'says %s is not saved, never reads for ever or claims what it cannot know',
    async (section) => {
      await awayOn(section);
      expect(await screen.findByText('Not saved on this phone yet.')).toBeTruthy();
      expect(screen.queryByText('Reading your settings')).toBeNull();
      expect(screen.queryByText(/Only this Mac|No profile yet/)).toBeNull();
      expect(screen.queryByRole('button', { name: 'Pair a device' })).toBeNull();
    },
  );
  it('offers no change but this device’s look', async () => {
    await awayOn('General');
    const stop = await screen.findByRole('switch', { name: /Ask before stopping/ });
    expect(stop.closest('fieldset:disabled')).toBeTruthy();
  });
});
