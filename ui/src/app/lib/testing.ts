// Builders for tests.
import type { ChatRow, ChatView, Message, RunRow, Step } from './contract';

export const row = (more: Partial<ChatRow> = {}): ChatRow => ({
  id: 'a',
  title: 'A chat',
  state: 'idle',
  unread: false,
  pinned: false,
  archived: false,
  profile: 'claude-work',
  harness: 'claude',
  folder: '~/Lemnos',
  latest: 'Done.',
  at: 1000,
  stepsWorking: 0,
  running: 0,
  open: false,
  ...more,
});
export const message = (more: Partial<Message> = {}): Message => ({
  id: 'm1',
  rev: 1,
  from: 'user',
  text: 'Hello',
  at: 1,
  state: 'sent',
  cut: false,
  ...more,
});
export const run = (more: Partial<RunRow> = {}): RunRow => ({
  id: 'r1',
  chat: 'a',
  title: 'A chat',
  ask: 'Hello',
  profile: 'claude-work',
  harness: 'claude',
  outcome: 'done',
  began: 2,
  blocked: 0,
  files: [],
  steps: 0,
  ...more,
});
export const step = (more: Partial<Step> = {}): Step => ({
  id: 's1',
  key: 's1',
  run: 'r1',
  rev: 1,
  began: 2,
  kind: 'read',
  label: 'Read a file',
  state: 'done',
  trimmed: false,
  cut: false,
  ...more,
});
export const view = (more: Partial<ChatView> = {}): ChatView => ({
  chat: row(),
  rev: 1,
  messages: [],
  runs: [],
  steps: [],
  older: false,
  olderMessages: false,
  more: false,
  ...more,
});
