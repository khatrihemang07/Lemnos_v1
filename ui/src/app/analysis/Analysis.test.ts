import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { fakeClient, NOW } from '../activity/fake';
import Analysis from './Analysis.svelte';

const open = async (over: { phone?: boolean; empty?: boolean; fail?: boolean } = {}) => {
  const fake = fakeClient(over);
  const view = render(Analysis, { client: fake.client, phone: !!over.phone, now: () => NOW });
  if (!over.fail) await screen.findByRole('heading', { name: 'Analysis' });
  await waitFor(() => expect(view.container.querySelector('h2, [role=alert]')).toBeTruthy());
  return view;
};
const days = (c: HTMLElement) => [...c.querySelectorAll<HTMLElement>('.an-day')];

describe('Analysis', () => {
  it('answers in its headings and marks estimates', async () => {
    const { container } = await open();
    expect(container.querySelector('h2')!.textContent).toMatch(/^About \$\d/);
    expect(days(container)).toHaveLength(7);
    expect(container.textContent).not.toMatch(/limit used|% used/);
  });

  it('picks a day with the keyboard and leaves it with Escape', async () => {
    const { container } = await open();
    const last = days(container)[6]!;
    expect(last.getAttribute('tabindex')).toBe('0');
    await fireEvent.keyDown(last, { key: 'ArrowLeft' });
    await waitFor(() => expect(days(container)[5]!.getAttribute('aria-pressed')).toBe('true'));
    expect(screen.getByRole('button', { name: 'Show all days' })).toBeTruthy();
    expect(container.querySelector('h2')!.textContent).toContain('yesterday, for');
    await fireEvent.keyDown(days(container)[5]!, { key: 'Escape' });
    expect(screen.queryByRole('button', { name: 'Show all days' })).toBeNull();
  });

  it('looks at one day alone when it is picked, and shows the split of failures', async () => {
    const { container } = await open();
    await fireEvent.click(screen.getByRole('button', { name: '30 days' }));
    await waitFor(() => expect(days(container)).toHaveLength(30));
    const all = () => container.querySelector('[data-s=which]')!.textContent;
    const period = all();
    expect(container.querySelector('.an-reason .an-sub')!.textContent).toMatch(
      /(Claude|Codex|Command Code) \d/,
    );
    await fireEvent.click(days(container)[29]!);
    await waitFor(() => expect(all()).not.toBe(period));
    expect(container.querySelector('h2')!.textContent).toContain('today, for');
    await fireEvent.click(screen.getByRole('button', { name: 'Show all days' }));
    await waitFor(() => expect(all()).toBe(period));
  });

  it('draws no chart of costs that were never given', async () => {
    const fake = fakeClient({});
    const query = fake.client.query.bind(fake.client);
    fake.client.query = (async (name: Parameters<typeof query>[0], input: never) => {
      const answer = (await query(name, input)) as { days?: { runsBy: object }[] };
      if (!answer.days) return answer;
      const days = answer.days.map((d) => ({ ...d, byHarness: {}, unpricedBy: d.runsBy }));
      return { ...answer, usd: undefined, days };
    }) as typeof query;
    const { container } = render(Analysis, { client: fake.client, now: () => NOW });
    await screen.findByText('Cost not given');
    expect(container.querySelector('.an-chart')).toBeNull();
    expect(screen.getByRole('list', { name: 'Tasks a day' }).textContent).toMatch(/\d+ task/);
  });

  it('has a table view', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: 'Show as table' }));
    expect(screen.getAllByRole('row')).toHaveLength(8);
    expect(screen.getByRole('columnheader', { name: 'Tasks' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Hide table' }).getAttribute('aria-expanded')).toBe(
      'true',
    );
  });

  it('changes period and AI', async () => {
    const { container } = await open();
    await fireEvent.click(screen.getByRole('button', { name: '30 days' }));
    await waitFor(() => expect(days(container)).toHaveLength(30));
    await fireEvent.click(screen.getByRole('button', { name: 'Codex' }));
    await waitFor(() => expect(container.querySelector('h2')!.textContent).toContain('with Codex'));
  });

  it('opens a long task in a sheet', async () => {
    const { container } = await open();
    await fireEvent.click(container.querySelector('.an-long')!);
    const sheet = screen.getByRole('dialog');
    expect(sheet.textContent).toContain('about $');
    await fireEvent.keyDown(sheet, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('has an empty and an error state', async () => {
    await open({ empty: true });
    await screen.findByText('No tasks in this period.');
    expect(screen.getByRole('heading', { name: 'Cost not given this week.' })).toBeTruthy();
    await open({ fail: true });
    expect(await screen.findByRole('alert')).toBeTruthy();
  });
});
