import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { fakeEngine } from '../settings/fake';
import Activity from './Activity.svelte';
import { fakeClient, NOW } from './fake';

const open = async (over: { phone?: boolean; empty?: boolean; fail?: boolean } = {}) => {
  const fake = fakeClient(over);
  const toast = vi.fn();
  const view = render(Activity, {
    client: fake.client,
    engine: over.empty ? undefined : fakeEngine().engine,
    phone: !!over.phone,
    toast,
    now: () => NOW,
  });
  if (!over.empty && !over.fail) await screen.findAllByText('Sort the seed list');
  return { ...view, fake, toast };
};
const items = (c: HTMLElement) => [...c.querySelectorAll<HTMLElement>('.ac-item')];

describe('Activity', () => {
  it('lists runs by day and opens the newest', async () => {
    const { container } = await open();
    expect(screen.getByRole('heading', { name: 'Today' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Yesterday' })).toBeTruthy();
    await screen.findByText('Every step');
    expect(items(container)[0]!.getAttribute('aria-current')).toBe('true');
  });

  it('never says that nothing changed', async () => {
    const { container } = await open();
    for (const item of items(container)) {
      await fireEvent.click(item);
      await screen.findByText('Every step');
      expect(container.textContent).not.toMatch(/no files|not reported|what really happened/i);
    }
  });

  it('puts blocked steps first and copies a command', async () => {
    const write = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText: write } });
    const { container, toast } = await open();
    await fireEvent.click(screen.getByText('Sort the seed list', { selector: 'b' }));
    await screen.findByText('Worth knowing');
    expect(container.querySelector('.ac-notes li')!.textContent).toContain('needs approval');
    const step = container.querySelector<HTMLElement>('[data-step="seeds-2"]')!;
    await fireEvent.click(step);
    const pane = step.nextElementSibling as HTMLElement;
    expect(within(pane).getByText('Why it was blocked')).toBeTruthy();
    await fireEvent.click(within(pane).getByRole('button', { name: 'Copy' }));
    await waitFor(() => expect(toast).toHaveBeenCalledWith('Command copied'));
    expect(write).toHaveBeenCalledWith(expect.stringContaining('check_sort.py'));
  });

  it('says when output was removed by the keeping setting', async () => {
    const { container } = await open();
    await fireEvent.click(screen.getByText('Fix it and explain each step', { selector: 'b' }));
    await waitFor(() => expect(container.querySelector('[data-step="explain-1"]')).toBeTruthy());
    await fireEvent.click(container.querySelector('[data-step="explain-1"]')!);
    expect(screen.getByText('Its output was removed by your keeping setting.')).toBeTruthy();
  });

  it('searches and clears', async () => {
    const { container } = await open();
    const box = screen.getByRole('searchbox', { name: 'Search activity' });
    await fireEvent.input(box, { target: { value: 'leeks' } });
    await waitFor(() => expect(items(container)).toHaveLength(1));
    await screen.findByText('Showing only the steps that match.');
    expect(container.querySelector('mark')).toBeTruthy();
    await fireEvent.input(box, { target: { value: 'nothing like this' } });
    await fireEvent.click(await screen.findByRole('button', { name: 'Clear search and filters' }));
    await waitFor(() => expect(items(container)).toHaveLength(4));
  });

  it('filters by one menu button, by keyboard too', async () => {
    const { container } = await open();
    await fireEvent.click(screen.getByRole('button', { name: 'Filter' }));
    const menu = screen.getByRole('menu');
    expect(document.activeElement?.textContent).toContain('All');
    await fireEvent.keyDown(menu, { key: 'ArrowDown' });
    await fireEvent.keyDown(menu, { key: 'ArrowDown' });
    await fireEvent.keyDown(menu, { key: 'ArrowDown' });
    await fireEvent.keyDown(menu, { key: 'Enter' });
    await waitFor(() => expect(items(container)).toHaveLength(1));
    expect(screen.getByRole('button', { name: 'Remove filter: Web' })).toBeTruthy();
  });

  it('moves with arrows between list and steps', async () => {
    const { container } = await open();
    await screen.findByText('Every step');
    items(container)[0]!.focus();
    await fireEvent.keyDown(items(container)[0]!, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(items(container)[1]);
    expect(items(container)[1]!.getAttribute('aria-current')).toBe('true');
    await waitFor(() => expect(container.querySelector('.ac-detail .ac-row')).toBeTruthy());
    await fireEvent.keyDown(document.activeElement!, { key: 'ArrowRight' });
    expect(document.activeElement?.closest('.ac-detail')).toBeTruthy();
    await fireEvent.keyDown(document.activeElement!, { key: 'ArrowLeft' });
    expect(document.activeElement).toBe(items(container)[1]);
  });

  it('asks again when something changes, keeping what is open', async () => {
    const { container, fake } = await open();
    await waitFor(() => expect(container.querySelector('[data-step="helper-0"]')).toBeTruthy());
    const run = fake.data.find((f) => f.run.id === 'helper')!;
    run.steps.push({ ...run.steps[1]!, id: 'late', key: 'late', rev: 99, label: 'A late step' });
    fake.changed();
    await screen.findByText('A late step');
    expect(container.querySelector('[data-step="helper-0"]')).toBeTruthy();
  });

  it('shows app and device events between runs, and alone under their filter', async () => {
    const { container } = await open();
    await screen.findByText(/Pixel paired/);
    expect(container.textContent).not.toContain('Message sent');
    await fireEvent.click(screen.getByRole('button', { name: 'Filter' }));
    await fireEvent.click(screen.getByRole('menuitemradio', { name: /App and devices/ }));
    await waitFor(() => expect(items(container)).toHaveLength(0));
    expect(container.querySelectorAll('.ac-event').length).toBeGreaterThan(0);
    expect(screen.getByText('App and device events are listed on the left.')).toBeTruthy();
    await fireEvent.input(screen.getByRole('searchbox'), { target: { value: 'browser' } });
    await waitFor(() => expect(container.querySelectorAll('.ac-event')).toHaveLength(1));
  });

  it('has an empty and an error state', async () => {
    await open({ empty: true });
    await screen.findByText(/Nothing has happened yet/);
    const { fake } = await open({ fail: true });
    expect(await screen.findByRole('alert')).toBeTruthy();
    expect(fake.acts).toEqual([]);
  });

  it('opens a run as its own page on a phone and goes back', async () => {
    await open({ phone: true });
    await fireEvent.click(screen.getByText('Sort the seed list', { selector: 'b' }));
    await screen.findByText('Every step');
    await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
    expect(screen.queryByText('Every step')).toBeNull();
    expect(document.activeElement?.getAttribute('data-run')).toBe('seeds');
  });
});
