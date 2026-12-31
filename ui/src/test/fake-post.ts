/** What the engine holds for the test module Post: three short threads, invented. */

export type Thread = {
  id: string;
  who: string;
  subject: string;
  text: string;
  unread: boolean;
  archived: boolean;
};

export type Postbox = {
  status: { state: 'ready' | 'disconnected' | 'signed_out'; reason: string | null };
  address: string | null;
};

export type FakePost = { threads?: Thread[]; postbox?: Partial<Postbox> };

export type Done = { message: string; token: string; undo: (() => void) | null };

export const thread = (id: string, who: string, subject: string): Thread => ({
  id,
  who,
  subject,
  text: `Hello, this is ${who}.`,
  unread: true,
  archived: false,
});

const THREADS = () => [
  thread('m1', 'Ada Vale', 'Lunch on Friday?'),
  thread('m2', 'Ben Orr', 'Draft contract'),
  thread('m3', 'Cleo Park', 'Walk on Sunday'),
];

export const invalid = (message: string) => ({ code: 'validation', message, details: null });
export const missing = (message: string) => ({ code: 'not_found', message, details: null });

export function fakePost(options: FakePost = {}) {
  const threads = structuredClone(options.threads ?? THREADS());
  let postbox: Postbox = {
    status: { state: 'ready', reason: null },
    address: 'sam@example.com',
    ...options.postbox,
  };
  const kept = () => threads.filter((t) => !t.archived);
  const find = (id: string) => {
    const found = threads.find((t) => t.id === id);
    if (!found) throw missing('No such post.');
    return found;
  };
  const done = (message: string, undo: (() => void) | null = null): Done => ({
    message,
    token: message,
    undo,
  });

  return {
    query(name: string, input: unknown) {
      const q = (input ?? {}) as { id?: string; q?: string };
      if (name === 'conversation') return find(q.id!);
      const words = (q.q ?? '').trim().toLowerCase();
      return {
        rows: kept().filter((t) => `${t.who} ${t.subject}`.toLowerCase().includes(words)),
        unread: kept().filter((t) => t.unread).length,
        postbox,
      };
    },
    act(name: string, input: unknown): Done {
      const i = (input ?? {}) as { id?: string; text?: string; to?: string };
      if (name === 'archive') {
        const t = find(i.id!);
        t.archived = true;
        return done(`Archived ${t.who}.`, () => {
          t.archived = false;
        });
      }
      if (name === 'reply') {
        const t = find(i.id!);
        return done(`Replied to ${t.who}.`, () => {});
      }
      if (name === 'send') {
        if (!i.to?.includes('@')) throw invalid('Enter a full email address.');
        return done('Sent.', () => {});
      }
      if (name === 'disconnect') {
        postbox = { status: { state: 'disconnected', reason: null }, address: null };
        return done('Disconnected.');
      }
      return done('');
    },
    waiting: () =>
      kept().map((t) => ({
        id: t.id,
        title: `Reply to ${t.who}`,
        subtitle: t.subject,
        since: '1 h',
      })),
  };
}
