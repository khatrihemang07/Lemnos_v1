/** A module with a searched list, a form, settings with subpages and a share of AI use. */
import { defineModule, type ItemView } from '../../../lib/modules/types';
import Add from './Add.svelte';
import Costs from './Costs.svelte';
import Settings from './Settings.svelte';

export const CONTRACT = 'test-errands';
const NEW = 'new:links';

export type ErrandsData = {
  input: { search?: string; sort?: string };
  list: { paused: boolean } | null;
  profile: { facts: number; waiting: string | null } | null;
  /** When it was read. */
  readAt: number;
};

export const PARTS = {
  profile: ['Profile', 'What forms are answered from.'],
  limits: ['Limits', 'A posting outside these stops.'],
  resumes: ['Resumes', 'The one that best matches a job is sent.'],
  logins: ['Sign-ins', 'Accounts on job sites.'],
} as const;

const add = (): ItemView => ({
  title: 'Add links',
  meta: '',
  name: 'the new links',
  body: { component: Add, props: {} },
  actions: [{ label: 'Cancel', close: true }],
});

export const errands = defineModule<ErrandsData>({
  id: 'errands',
  contract: CONTRACT,
  icon: 'send',
  tint: 'grey',
  emptyData: { input: {}, list: null, profile: null, readAt: 0 },
  queried: true,
  settings: Settings,
  aiUsage: Costs,
  subpages: Object.fromEntries(Object.entries(PARTS).map(([id, [name]]) => [id, name])),
  settingsRows: [
    { name: 'Pause applying' },
    ...Object.entries(PARTS).map(([subpage, [name]]) => ({ name, subpage })),
  ],
  async load(query, view) {
    const input = (view?.state ?? {}) as ErrandsData['input'];
    const list = (await query('list', input)) as ErrandsData['list'];
    const profile = (await query('profile')) as ErrandsData['profile'];
    return { input, list, profile, readAt: Date.now() };
  },
  list: () => ({ count: '', sections: [], empty: { title: 'No jobs yet', text: 'Add links.' } }),
  item: (_, id) => (id === NEW ? add() : null),
  entries: () => [],
  newItems: [{ id: NEW, label: 'Add links' }],
});
