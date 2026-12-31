import { defineModule, type Section } from '../../lib/modules/types';
import { type ChatQueries, type ChatRow, CONTRACT } from './types';

type Data = { chats: ChatRow[] };

export const chat = defineModule<Data>({
  id: 'chat',
  contract: CONTRACT,
  icon: 'chat',
  tint: 'chat',
  emptyData: { chats: [] },
  async load(query) {
    return { chats: (await query('list', {})) as ChatQueries['list']['result'] };
  },
  list({ chats }) {
    const rows = chats.map((c) => ({ id: c.id, title: c.title, sub: '' }));
    const sections: Section[] = rows.length ? [{ label: 'Chats', rows }] : [];
    return {
      count: chats.length === 1 ? '1 chat' : `${chats.length} chats`,
      sections,
      empty: { title: 'No chats yet', text: 'Your chats will be listed here.' },
    };
  },
  // A chat cannot be opened yet.
  item: () => null,
  entries: () => [],
});
