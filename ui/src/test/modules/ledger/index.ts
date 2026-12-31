/** A module with places of its own, buttons in the header and items that open in the dialog. */
import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemRead,
  type ItemView,
} from '../../../lib/modules/types';
import type { Payment } from '../../fake-ledger';
import Body from './Body.svelte';
import Screen from './Screen.svelte';
import Tools from './Tools.svelte';

export const CONTRACT = 'test-ledger';
const NEW = 'new:statements';

export type LedgerView = { place?: 'overview' | 'transactions'; tmonth?: string };
export type LedgerData = {
  /** The question this answers. */
  asked: string;
  overview: { month: string } | null;
  rows: Payment[];
};

function payment(context: ItemContext): ItemView {
  const read = (context.read ?? { state: 'loading' }) as ItemRead<Payment>;
  const choose: Action = { label: 'Choose a category', run: () => {} };
  return {
    title: read.value?.name ?? 'Payment',
    meta: read.value?.amount ?? '',
    name: read.value?.name ?? 'this payment',
    body: { component: Body, props: { read } },
    actions: [{ label: 'Done', main: true, close: true }],
    keys: { c: choose },
    commands: [{ label: 'Choose a category', icon: 'tag', action: choose }],
  };
}

export const ledger = defineModule<LedgerData>({
  id: 'ledger',
  contract: CONTRACT,
  icon: 'file',
  tint: 'grey',
  keepsPast: true,
  shortcuts: [['Choose a category', 'C']],
  emptyData: { asked: '', overview: null, rows: [] },
  queried: true,
  async load(query, view) {
    const state = (view?.state ?? {}) as LedgerView;
    const overview = (await query('overview')) as { month: string };
    const month = state.tmonth;
    const rows =
      state.place === 'transactions'
        ? ((await query('transactions', { month })) as { rows: Payment[] }).rows
        : [];
    return { asked: JSON.stringify({ month }), overview, rows };
  },
  open: (query, id) => query('transaction', { id }),
  list: () => ({
    count: '',
    sections: [],
    empty: { title: 'No statements yet', text: 'Add your statements.' },
  }),
  screen: Screen,
  tools: Tools,
  item: (_, id, context) =>
    id === NEW
      ? {
          title: 'Add statements',
          meta: '',
          name: 'the new statements',
          body: { component: Body, props: {} },
          actions: [{ label: 'Cancel', close: true }],
        }
      : payment(context),
  entries: (data) =>
    data.rows.map((p) => ({ id: p.id, label: p.name, hint: p.amount, section: 'Ledger' })),
  newItems: [{ id: NEW, label: 'Add statements', short: 'Add' }],
});
