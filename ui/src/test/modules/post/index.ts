/** A module with a screen of its own that takes the window and shows its items on it. */
import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemRead,
  type ItemView,
} from '../../../lib/modules/types';
import type { Postbox, Thread } from '../../fake-post';
import Body from './Body.svelte';
import Compose from './Compose.svelte';
import Screen from './Screen.svelte';
import Settings from './Settings.svelte';
import Waiting from './Waiting.svelte';

export const CONTRACT = 'test-post';

export type PostData = {
  rows: Thread[];
  unread: number;
  postbox: Postbox | null;
  q: string;
  found: Thread[];
};

const EXAMPLES: Record<string, string> = {
  brief: 'Hi Alex,\n\nTuesday at 14:00 works.',
  neutral: 'Hi Alex,\n\nI would be glad to talk. Tuesday at 14:00 works well.',
  warm: 'Hi Alex,\n\nThat is lovely to hear. I would be very glad to talk on Tuesday.',
};

const NEW = 'new:post';

function compose({ drafts }: ItemContext): ItemView {
  const keys = ['to', 'subject', 'body'].map((k) => `post:${NEW}:${k}`);
  const read = (i: number) => drafts.get(keys[i]!) ?? '';
  const send: Action = {
    label: 'Send',
    style: 'primary',
    main: true,
    deliberate: true,
    errorField: 'c-to',
    act: () => ({ name: 'send', input: { to: read(0), subject: read(1), text: read(2) } }),
  };
  return {
    title: 'Write a post',
    meta: '',
    name: 'the new post',
    body: { component: Compose, props: {} },
    drafts: keys,
    actions: [send, { label: 'Cancel', close: true }],
  };
}

function open(data: PostData, id: string, context: ItemContext): ItemView {
  const { drafts } = context;
  const read = (context.read ?? { state: 'loading' }) as ItemRead<Thread>;
  const t = read.value;
  const summary = [...data.rows, ...data.found].find((r) => r.id === id);
  const field = `reply-${id}`;
  const replying = `post:replying:${id}`;
  const text = `post:reply:${id}`;
  const shows = !!t && drafts.get(replying) !== undefined;
  const reply: Action = {
    label: 'Reply',
    style: 'primary',
    main: true,
    run: () => drafts.set(replying, 'yes'),
    focus: field,
  };
  const send: Action = {
    label: 'Send reply',
    style: 'primary',
    main: true,
    deliberate: true,
    stays: true,
    spends: true,
    errorField: field,
    check: () =>
      drafts.get(text)?.trim() ? null : { field, message: 'Write a reply before sending.' },
    act: () => ({ name: 'reply', input: { id, text: drafts.get(text) } }),
  };
  const archive: Action = { label: 'Archive', act: () => ({ name: 'archive', input: { id } }) };
  return {
    title: t?.subject ?? summary?.subject ?? 'Post',
    meta: t?.who ?? summary?.who ?? '',
    name: t?.who ?? summary?.who ?? 'this post',
    body: { component: Body, props: { read, reply: shows } },
    actions: t ? [shows ? send : reply, archive] : summary ? [archive] : [],
    keys: t ? { e: archive } : {},
    drafts: t ? [replying, text] : [],
    note: shows ? `Sends from ${data.postbox?.address}.` : '',
    commands: t ? [{ label: 'Archive', icon: 'archive', key: 'E', action: archive }] : [],
  };
}

export const post = defineModule<PostData>({
  id: 'post',
  contract: CONTRACT,
  icon: 'chat',
  tint: 'chat',
  shortcuts: [['Archive post', 'E']],
  miniLabel: (figure) => `${figure.unit} post`,
  settingExample: (key, value) => (key === 'tone' ? (EXAMPLES[value('tone')] ?? null) : null),
  emptyData: { rows: [], unread: 0, postbox: null, q: '', found: [] },
  keeps: (key) => key.startsWith('post:'),
  screen: Screen,
  fills: true,
  waiting: Waiting,
  show: (id, main) => ({ open: id, reply: main }),
  queried: true,
  settings: Settings,
  subpages: { google: 'Google account' },
  settingsRows: [{ name: 'Google account', subpage: 'google' }],
  async load(query, view) {
    const q = ((view?.state ?? {}) as { q?: string }).q?.trim() ?? '';
    type List = Pick<PostData, 'rows' | 'unread' | 'postbox'>;
    const list = (await query('list', {})) as List;
    const found = q ? ((await query('list', { q })) as List).rows : [];
    return { ...list, q, found };
  },
  open: (query, id) => query('conversation', { id }),
  shown: (id) => ({ name: 'opened', input: { id } }),
  list: () => ({ count: '', sections: [], empty: { title: '', text: '' } }),
  item: (data, id, context) => (id === NEW ? compose(context) : open(data, id, context)),
  entries: (data) =>
    data.rows.map((t) => ({ id: t.id, label: t.subject, hint: t.who, section: 'Post' })),
  newItems: [{ id: NEW, label: 'Write a post', short: 'Write' }],
});
