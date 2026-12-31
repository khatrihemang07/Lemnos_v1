/** What the engine holds for the test module Ledger, invented. */
import { type Done, missing } from './fake-post';

export type Payment = { id: string; name: string; category: string; amount: string };

export function fakeLedger() {
  const payments: Payment[] = [
    { id: 't1', name: 'Maple Residency', category: 'Home and bills', amount: '1,200' },
    { id: 't2', name: 'Fernlight Grocers', category: 'Groceries', amount: '48' },
  ];
  const categories: string[] = [];
  return {
    query(name: string, input: unknown) {
      const q = (input ?? {}) as { id?: string; month?: string };
      if (name === 'overview') return { month: '2026-12', categories: [...categories] };
      if (name === 'transactions') return { month: q.month, rows: payments };
      const found = payments.find((p) => p.id === q.id);
      if (!found) throw missing('No such payment.');
      return found;
    },
    act(name: string, input: unknown): Done {
      if (name !== 'category_save') return { message: '', token: '', undo: null };
      categories.push((input as { name: string }).name);
      return { message: 'Category saved.', token: 'category', undo: () => void categories.pop() };
    },
  };
}
