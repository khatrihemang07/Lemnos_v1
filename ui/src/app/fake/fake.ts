// A pretend engine with invented chats. It plays live steps, keeps the queue and answers the
// contract's queries and acts, so the screens can be built and tested without the real one.

import { ApiError } from '../../lib/client/client';
import type {
  Acts,
  ChatRow,
  Client,
  Device,
  Message,
  Profile,
  Queries,
  Question,
  RunRow,
  Skill,
  Step,
  StepKind,
} from '../lib/contract';
import { findLast } from '../lib/last';

export type Mode = 'home' | 'chat' | 'quiet' | 'away' | 'empty' | 'error' | 'states' | 'asks';
type Chat = { row: ChatRow; messages: Message[]; runs: RunRow[]; steps: Step[] };
type Plan = [StepKind, string, string, number];
type Script = {
  steps: Plan[];
  text: string;
  files: { path: string; added: number; removed: number; diff: string }[];
  /** Asked when this step is reached; the work waits for the answer. */
  ask?: { at: number; questions: Question[] };
};
type Job = {
  script: Script;
  run: RunRow;
  i: number;
  secs: number;
  words: number;
  answer?: Message;
  /** Messages given to the tool and not yet taken in. */
  said: Message[];
};

const PROFILES: Profile[] = [
  {
    id: 'claude-work',
    name: 'Claude work',
    harness: 'claude',
    models: ['Opus 5.6', 'Sonnet 5.6', 'Haiku 5.5'],
    isDefault: true,
  },
  {
    id: 'claude-personal',
    name: 'Claude personal',
    harness: 'claude',
    models: ['Sonnet 5.6', 'Opus 5.6'],
    isDefault: false,
  },
  {
    id: 'codex',
    name: 'Codex',
    harness: 'codex',
    models: ['GPT 6 Luna', 'GPT 5.6 Luna'],
    isDefault: false,
  },
  {
    id: 'command',
    name: 'Command Code',
    harness: 'commandCode',
    models: ['DeepSeek V4.1 Flash', 'DeepSeek V4'],
    isDefault: false,
  },
];

const CODE =
  '```\nexport function total(lines, rate) {\n  const sum = lines.reduce((s, l) => s + l.price, 0);\n  return round(sum * (1 + rate));\n}\n```';
const added = (path: string, n: number) => ({
  path,
  added: n,
  removed: 0,
  diff: '+first lines of the new version',
});
const SCRIPTS: Record<string, Script> = {
  notes: {
    steps: [
      ['think', 'Thinking', 'Thought about it', 3],
      ['read', 'Reading invoices.csv', 'Read invoices.csv', 3],
      ['change', 'Writing note-1042.md', 'Wrote note-1042.md', 5],
      ['change', 'Writing note-1047.md', 'Wrote note-1047.md', 5],
      ['run', 'Checking the amounts', 'Checked the amounts', 4],
    ],
    text: 'Both notes are ready to read:\n\n- `note-1042.md`\n- `note-1047.md`\n\nEach says the total was **one cent** too high, says sorry, and gives the right amount. I have not sent them.',
    files: [added('note-1042.md', 9), added('note-1047.md', 9)],
  },
  page: {
    steps: [
      ['read', 'Reading books.csv', 'Read books.csv', 3],
      ['change', 'Writing index.html', 'Wrote index.html', 8],
      ['change', 'Writing style.css', 'Wrote style.css', 7],
      ['run', 'Opening the page to check it', 'Opened the page', 5],
      ['change', 'Fixing the dates', 'Fixed the dates', 4],
    ],
    text: 'The page is ready in `Lemnos/reading-list`. It lists **61 books**, newest first, and works offline.',
    files: [added('index.html', 84), added('style.css', 52)],
  },
  disk: {
    steps: [
      ['run', 'Measuring the largest folders', 'Measured the largest folders', 14],
      ['read', 'Looking inside Developer', 'Looked inside Developer', 6],
      ['think', 'Thinking', 'Thought about it', 4],
    ],
    text: 'Mostly old build files:\n\n- **38 GB** old build files, in 11 projects\n- **14 GB** phone simulators\n- **11 GB** photos\n\nNothing was deleted. The build files can all be made again.',
    files: [],
  },
  quick: {
    steps: Array.from(
      { length: 12 },
      (_, i): Plan => ['read', `Reading part ${i + 1}`, `Read part ${i + 1}`, 1],
    ),
    text: 'All twelve parts are read.',
    files: [],
  },
  drink: {
    steps: [
      ['think', 'Thinking', 'Thought about it', 2],
      ['change', 'Writing the order', 'Wrote the order', 4],
    ],
    text: 'Noted. The order is written.',
    files: [],
    ask: {
      at: 1,
      questions: [
        {
          question: 'Tea or coffee?',
          options: [
            { label: 'Tea', description: 'A pot for the table' },
            { label: 'Coffee', description: 'Filter, made fresh' },
          ],
          multi: false,
        },
      ],
    },
  },
  breakfast: {
    steps: [
      ['read', 'Reading team.csv', 'Read team.csv', 3],
      ['change', 'Writing order.md', 'Wrote order.md', 5],
    ],
    text: 'The order is in `order.md`.',
    files: [],
    ask: {
      at: 1,
      questions: [
        {
          question: 'Which day should the breakfast be?',
          header: 'Day',
          options: [
            { label: 'Tuesday', description: 'Nine people are in the office' },
            {
              label: 'Thursday',
              description: 'Twelve people are in, but the room is taken until ten',
            },
          ],
          multi: false,
        },
        {
          question: 'What should be on the table?',
          header: 'Food',
          options: [
            { label: 'Bread and cheese' },
            { label: 'Fruit' },
            { label: 'Pastries', description: 'From the bakery around the corner' },
          ],
          multi: true,
        },
      ],
    },
  },
  any: {
    steps: [
      ['think', 'Thinking', 'Thought about it', 2],
      ['read', 'Looking through the folder', 'Looked through the folder', 3],
      ['change', 'Making the change', 'Made the change', 5],
      ['run', 'Checking the result', 'Checked the result', 4],
    ],
    text: 'Done. I made the change and checked it.',
    files: [{ path: 'main.ts', added: 14, removed: 3, diff: '-const old = 1;\n+const next = 2;' }],
  },
};

const skill = (name: string, description: string): Skill => ({ name, description });
const SKILLS: Record<string, Skill[]> = {
  claude: [
    skill('tdd', 'Write the test first, then the code that passes it'),
    skill('code-review', 'Review the changes for bugs and unclear parts'),
    skill('research', 'Look into a question and write down what was found'),
    skill('release-notes', 'Turn the last changes into notes a person can read'),
    skill('tidy', 'Sort a folder and say what moved'),
  ],
  codex: [
    skill('code-review', 'Review the changes for bugs and unclear parts'),
    skill('tdd-loop', 'Red, green, then tidy'),
    skill('plan', 'Write the steps before starting'),
  ],
  commandCode: [skill('commit', 'Write the commit message and commit')],
  address: [],
};

const DAY = 86_400_000;

/** A step as a long answer carries it: much output is only its beginning and end. */
const short = (s: Step): Step =>
  s.output && s.output.length > 2000
    ? { ...s, output: `${s.output.slice(0, 1000)}\n…\n${s.output.slice(-1000)}`, cut: true }
    : s;

/** A message as a list carries it: a very long one is only its beginning and end. */
const shortMessage = (m: Message): Message =>
  m.text.length > 16_000
    ? { ...m, text: `${m.text.slice(0, 8000)}\n…\n${m.text.slice(-8000)}`, cut: true }
    : m;

export class FakeClient implements Client {
  /** How many steps and messages one answer holds. */
  page = 200;
  messagePage = 100;
  #chats: Chat[] = [];
  #rev = 1;
  #n = 0;
  #listeners = new Set<() => void>();
  #jobs = new Map<string, Job>();
  #queue: string[] = [];
  #timer: ReturnType<typeof setInterval> | undefined;
  #away: boolean;
  #error: boolean;
  #savedAt = Date.now() - 12 * 60_000;
  /** How far `tick` has moved past the real clock. */
  #skip = 0;
  contextMenu?: Client['contextMenu'];
  /** When each open tool last had a turn. */
  #used = new Map<string, number>();

  constructor(
    mode: Mode = 'home',
    readonly kind: Device['kind'] = 'mac',
  ) {
    this.#away = mode === 'away';
    this.#error = mode === 'error';
    if (mode !== 'empty') this.#seed(mode);
  }

  /** Lets live steps play by themselves. */
  play(): () => void {
    this.#timer ??= setInterval(() => this.tick(1, false), 1000);
    return () => {
      clearInterval(this.#timer);
      this.#timer = undefined;
    };
  }

  device(): Device {
    return { kind: this.kind, away: this.#away, savedAt: this.#away ? this.#savedAt : undefined };
  }

  setAway(away: boolean): void {
    this.#away = away;
    this.#savedAt = this.#now();
    this.#changed();
  }

  onChange(listener: () => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  async profiles(): Promise<Profile[]> {
    return PROFILES;
  }

  async query<N extends keyof Queries>(
    name: N,
    input: Queries[N]['input'],
  ): Promise<Queries[N]['answer']> {
    if (this.#error) {
      this.#error = false;
      throw new Error('Lemnos could not open its saved chats.');
    }
    const answer = (value: unknown) => structuredClone(value) as Queries[N]['answer'];
    if (name === 'folders') return answer(['~/Lemnos', '~/Code/ledger', '~/Pictures/Lisbon']);
    if (name === 'skills') {
      const { profile } = input as Queries['skills']['input'];
      return answer(SKILLS[PROFILES.find((p) => p.id === profile)?.harness ?? 'address']);
    }
    if (name === 'terminalCommand') {
      const { row, runs } = this.#get((input as Queries['terminalCommand']['input']).chat);
      if (!runs.length) throw new Error('This chat has not started yet.');
      const tool = row.harness === 'commandCode' ? 'cmd' : row.harness;
      return answer(`cd ${row.folder} && ${tool} --resume ${row.id}`);
    }
    if (name === 'list') {
      const archived = !!(input as Queries['list']['input']).archived;
      const rows = this.#chats.map((c) => this.#row(c)).filter((r) => r.archived === archived);
      return answer(rows.sort((a, b) => b.at - a.at));
    }
    if (name === 'chat') {
      const { id, after, before } = input as Queries['chat']['input'];
      const c = this.#get(id);
      const page = { chat: this.#row(c), runs: c.runs, more: false, older: false };
      if (before !== undefined) {
        const held: { id: string }[] = before.startsWith('m') ? c.messages : c.steps;
        const to = held.findIndex((x) => x.id === before);
        const of = before.startsWith('m') ? this.messagePage : this.page;
        const from = Math.max(0, to - of);
        const messages = before.startsWith('m');
        return answer({
          ...page,
          rev: 0,
          messages: messages ? c.messages.slice(from, to).map(shortMessage) : [],
          steps: messages ? [] : c.steps.slice(from, to).map(short),
          older: !messages && from > 0,
          olderMessages: messages && from > 0,
        });
      }
      const changed =
        after === undefined
          ? []
          : c.steps.filter((s) => s.rev > after).sort((a, b) => a.rev - b.rev);
      const more = changed.length > this.page;
      const rev = more ? changed[this.page - 1]!.rev : this.#rev;
      const messages =
        after === undefined
          ? c.messages.slice(-this.messagePage)
          : c.messages.filter((m) => m.rev > after);
      return answer({
        ...page,
        rev,
        messages: messages.map(shortMessage),
        steps: (after === undefined ? c.steps.slice(-this.page) : changed.slice(0, this.page)).map(
          short,
        ),
        older: after === undefined && c.steps.length > this.page,
        olderMessages: after === undefined && c.messages.length > this.messagePage,
        more,
      });
    }
    if (name === 'message') {
      const { id } = input as Queries['message']['input'];
      const message = this.#chats.flatMap((c) => c.messages).find((m) => m.id === id);
      if (!message) throw new Error('That message is gone.');
      return answer(message);
    }
    if (name === 'step') {
      const { id } = input as Queries['step']['input'];
      const step = this.#chats.flatMap((c) => c.steps).find((s) => s.id === id);
      if (!step) throw new Error('That step is gone.');
      return answer(step);
    }
    throw new Error(`The fake engine has no ${name}.`);
  }

  async act<N extends keyof Acts>(name: N, input: Acts[N]['input']): Promise<Acts[N]['answer']> {
    if (this.#away) throw new Error('Your Mac is away.');
    const out = this.#do(name, input as never);
    this.#next();
    this.#changed();
    return out as Acts[N]['answer'];
  }

  /** Moves the pretend work on by whole seconds. */
  tick(seconds = 1, skip = true): void {
    for (let s = 0; s < seconds; s++) {
      if (skip) this.#skip += 1000;
      for (const [id, job] of [...this.#jobs]) this.#advance(this.#get(id), job);
      this.#next();
      // Ten quiet minutes, and the tool is closed.
      for (const [id, at] of this.#used)
        if (!this.#jobs.has(id) && this.#now() - at >= 600_000) this.#close(id);
    }
    this.#changed();
  }

  #now(): number {
    return Date.now() + this.#skip;
  }
  #changed(): void {
    for (const l of this.#listeners) l();
  }
  #get(id: string): Chat {
    const chat = this.#chats.find((c) => c.row.id === id);
    if (!chat) throw new ApiError('not_found', 'This chat is gone.');
    return chat;
  }

  #do(name: keyof Acts, input: Record<string, never>): unknown {
    const data = input as unknown as Acts['send']['input'] &
      Acts['rename']['input'] & { on: boolean };
    if (name === 'send') return this.#send(data);
    if (name === 'stopAll') {
      this.#queue = [];
      for (const c of this.#chats) if (c.row.state === 'queued') this.#settle(c, 'stopped');
      for (const id of [...this.#jobs.keys()]) this.#end(this.#get(id), 'stopped');
      return;
    }
    if (name === 'deleteAll') {
      this.#used.clear();
      this.#chats = [];
      this.#jobs.clear();
      this.#queue = [];
      return;
    }
    if (name === 'export') return structuredClone(this.#chats);
    const c = this.#get(data.chat!);
    const row = c.row;
    if (name === 'answer') {
      const { id, answers } = input as unknown as Acts['answer']['input'];
      const job = this.#jobs.get(row.id);
      if (!job || row.asks?.id !== id) throw new Error('That question has already been answered.');
      this.#answered(c, job, answers);
    } else if (name === 'close') {
      if (this.#jobs.has(row.id)) throw new Error('It is still working.');
      this.#close(row.id);
    } else if (name === 'stop') {
      this.#queue = this.#queue.filter((id) => id !== row.id);
      if (this.#jobs.has(row.id)) this.#end(c, 'stopped');
      else this.#settle(c, 'stopped');
    } else if (name === 'carryOn') this.#begin(c);
    else if (name === 'giveTo') {
      const stuck = ['limited', 'waiting', 'failed'].includes(row.state);
      this.#close(row.id);
      this.#use(row, data.profile, data.model);
      if (stuck) this.#begin(c);
    } else if (name === 'wait') {
      if (!row.resetsAt) throw new Error('This limit does not say when it resets.');
      row.state = 'waiting';
    } else if (name === 'cancelWait') row.state = 'limited';
    else if (name === 'rename') row.title = data.title.trim() || row.title;
    else if (name === 'pin') row.pinned = data.on;
    else if (name === 'archive') {
      row.archived = data.on;
      if (!this.#jobs.has(row.id)) this.#close(row.id);
    } else if (name === 'read') row.unread = !data.on;
    else if (name === 'delete') {
      this.#close(row.id);
      this.#jobs.delete(row.id);
      this.#chats = this.#chats.filter((x) => x !== c);
    }
  }

  #use(row: ChatRow, profile?: string, model?: string): void {
    const p = PROFILES.find((x) => x.id === profile);
    if (!p) return;
    row.profile = p.id;
    row.harness = p.harness;
    row.model = row.chosen = model;
  }

  #open(row: ChatRow): void {
    if (row.harness === 'address') return;
    row.open = true;
    this.#used.set(row.id, this.#now());
    // Three at most: the longest idle goes first.
    const idle = [...this.#used].filter(([id]) => !this.#jobs.has(id) && id !== row.id);
    for (const [id] of idle.sort((a, b) => a[1] - b[1])) {
      if (this.#used.size <= 3) break;
      this.#close(id);
    }
  }

  #close(id: string): void {
    this.#used.delete(id);
    const chat = this.#chats.find((c) => c.row.id === id);
    if (!chat) return;
    chat.row.open = false;
    chat.row.running = 0;
  }

  /** One quiet step for each question, with what was answered. */
  #answered(c: Chat, job: Job, answers?: string[][]): void {
    const asks = c.row.asks!;
    const now = this.#now();
    asks.questions.forEach((q, i) => {
      const key = `ask:${asks.id}:${i}`;
      c.steps.push({
        id: key,
        key,
        run: job.run.id,
        rev: ++this.#rev,
        kind: 'other',
        label: `${q.question} ${answers?.[i]?.join(', ') ?? 'Not answered'}`,
        state: 'done',
        began: now,
        ended: now,
        trimmed: false,
        cut: false,
      });
    });
    job.run.steps = c.steps.filter((s) => s.run === job.run.id).length;
    c.row.asks = undefined;
  }

  #send({ chat, text, skill, profile, model, folder }: Acts['send']['input']): string {
    if (chat && folder) throw new Error('A chat keeps its folder.');
    let c: Chat;
    if (chat) c = this.#get(chat);
    else {
      const id = `n${++this.#n}`;
      const title = text.length > 80 ? `${text.slice(0, 79).trim()}…` : text;
      c = this.#chat({ id, title, folder: folder || '~/Lemnos' });
      this.#chats.push(c);
    }
    this.#use(c.row, profile, model);
    const message = this.#say(c, 'user', text);
    c.row.at = this.#now();
    c.row.unread = false;
    // Claude and Codex take a message in at their next step; a skill is always its own run.
    const job = this.#jobs.get(c.row.id);
    const takes = c.row.harness === 'claude' || c.row.harness === 'codex';
    const behind = c.messages.some((m) => m !== message && m.state === 'sent' && !m.run);
    if (job && takes && !behind && !skill && job.i < job.script.steps.length) {
      message.run = job.run.id;
      message.at = Math.max(message.at, job.run.began + 1);
      job.said.push(message);
    }
    // Short steps one after another, to see that the status holds still.
    const script = text.includes('quickly')
      ? 'quick'
      : /tea or coffee/i.test(text)
        ? 'drink'
        : undefined;
    if (!this.#jobs.has(c.row.id) && !this.#queue.includes(c.row.id)) this.#begin(c, script);
    return c.row.id;
  }

  /** A chat's row, with its steps at work counted and the first begun named. */
  #row(c: Chat): ChatRow {
    const working = c.steps.filter((s) => s.state === 'working').sort((a, b) => a.began - b.began);
    const [first] = working;
    return { ...c.row, stepsWorking: working.length, step: first?.label ?? c.row.step };
  }

  #chat(row: Partial<ChatRow> & { id: string; title: string }): Chat {
    return {
      row: {
        state: 'idle',
        unread: false,
        pinned: false,
        archived: false,
        profile: 'claude-work',
        harness: 'claude',
        model: 'Opus 5.6',
        chosen: 'Opus 5.6',
        folder: '~/Lemnos',
        latest: '',
        at: this.#now(),
        stepsWorking: 0,
        open: false,
        running: 0,
        ...row,
      },
      messages: [],
      runs: [],
      steps: [],
    };
  }

  #say(c: Chat, from: 'user' | 'ai', text: string, more: Partial<Message> = {}): Message {
    const message: Message = {
      id: `m${++this.#n}`,
      rev: ++this.#rev,
      from,
      text,
      at: this.#now(),
      state: from === 'user' ? 'sent' : 'done',
      cut: false,
      ...more,
    };
    c.messages.push(message);
    c.row.latest = text;
    return message;
  }

  /** Starts a run now, or puts the chat in the queue when three already work. */
  #begin(c: Chat, script = 'any', from = 0, why?: string): void {
    const row = c.row;
    row.unread = false;
    row.resetsAt = undefined;
    row.reason = undefined;
    if (this.#jobs.size >= 3) {
      row.state = 'queued';
      this.#queue.push(row.id);
      return;
    }
    const plan = SCRIPTS[script === 'any' && row.id === 'invoice' ? 'notes' : script]!;
    const began = this.#now();
    const run: RunRow = {
      id: `r${++this.#n}`,
      chat: row.id,
      title: row.title,
      ask: why ?? findLast(c.messages, (m) => m.from === 'user')?.text ?? '',
      why,
      profile: row.profile,
      harness: row.harness,
      model: row.model,
      outcome: 'working',
      began,
      blocked: 0,
      files: [],
      steps: 0,
    };
    c.runs.push(run);
    for (const m of c.messages)
      if (m.state === 'sent') Object.assign(m, { state: 'done', run: run.id, rev: ++this.#rev });
    const job: Job = { script: plan, run, i: from, secs: 0, words: 0, said: [] };
    this.#jobs.set(row.id, job);
    Object.assign(row, { state: 'working', began, at: began });
    this.#open(row);
    for (let i = 0; i < from; i++) this.#step(c, job, i, 'done');
    this.#step(c, job, from, 'working');
  }

  #step(c: Chat, job: Job, i: number, state: 'working' | 'done'): void {
    const [kind, doing, done, secs] = job.script.steps[i]!;
    const key = `${job.run.id}-${i}`;
    const held = c.steps.find((s) => s.id === key);
    const now = this.#now();
    const file =
      state === 'done' && kind === 'change'
        ? (job.script.files.find((f) => done.includes(f.path)) ?? job.script.files[0])
        : undefined;
    const step: Step = {
      id: key,
      key,
      run: job.run.id,
      rev: ++this.#rev,
      kind,
      state,
      label: state === 'done' ? done : doing,
      began: held?.began ?? (state === 'done' ? now - secs * 1000 : now),
      ended: state === 'done' ? now : undefined,
      trimmed: false,
      cut: false,
      command: kind === 'run' ? 'npm test' : undefined,
      output: kind === 'run' && state === 'done' ? 'All checks passed' : undefined,
      files: file ? [file] : undefined,
    };
    if (held) Object.assign(held, step);
    else c.steps.push(step);
    job.run.steps = c.steps.filter((s) => s.run === job.run.id).length;
    c.row.step = step.label;
  }

  #advance(c: Chat, job: Job): void {
    const { script } = job;
    if (c.row.asks) return;
    job.secs += 1;
    if (job.i < script.steps.length) {
      if (job.secs < script.steps[job.i]![3]) return;
      this.#step(c, job, job.i, 'done');
      job.secs = 0;
      job.i += 1;
      for (const m of job.said.splice(0)) Object.assign(m, { state: 'done', rev: ++this.#rev });
      if (script.ask?.at === job.i)
        c.row.asks = { id: `q${++this.#n}`, questions: script.ask.questions };
      if (job.i < script.steps.length) this.#step(c, job, job.i, 'working');
      else c.row.step = 'Writing the answer';
      return;
    }
    const parts = script.text.split(/(?<=\s)/);
    job.words = Math.min(parts.length, job.words + 10);
    const text = parts.slice(0, job.words).join('');
    job.answer ??= this.#say(c, 'ai', '', {
      run: job.run.id,
      harness: job.run.harness,
      state: 'writing',
    });
    Object.assign(job.answer, { text, rev: ++this.#rev });
    c.row.latest = text;
    if (job.words >= parts.length) this.#end(c, 'done');
  }

  #end(c: Chat, outcome: 'done' | 'stopped'): void {
    const job = this.#jobs.get(c.row.id)!;
    if (c.row.asks) this.#answered(c, job);
    // Given and never taken in: it waits again.
    for (const m of job.said.splice(0)) Object.assign(m, { run: undefined, rev: ++this.#rev });
    this.#jobs.delete(c.row.id);
    // As the real one: what it had put in the background goes on.
    c.row.running = outcome === 'stopped' && c.row.harness === 'commandCode' ? 1 : 0;
    const working = c.steps.find((s) => s.run === job.run.id && s.state === 'working');
    if (working)
      Object.assign(working, {
        state: outcome === 'done' ? 'done' : 'failed',
        ended: this.#now(),
        rev: ++this.#rev,
      });
    const files = outcome === 'done' ? job.script.files.map((f) => f.path) : job.run.files;
    Object.assign(job.run, {
      outcome,
      ended: this.#now(),
      files,
      usage: {
        input: 20_000,
        cacheRead: 8000,
        cacheWrite: 0,
        output: 900,
        usd: 0.12,
        estimated: false,
      },
    });
    if (job.answer) Object.assign(job.answer, { state: 'done', rev: ++this.#rev });
    else this.#say(c, 'ai', '', { run: job.run.id, harness: job.run.harness });
    this.#settle(c, outcome === 'done' ? 'idle' : 'stopped');
    if (c.row.open) this.#used.set(c.row.id, this.#now());
    c.row.unread = outcome === 'done';
    // A message sent while it worked starts its own run.
    if (outcome === 'done' && c.messages.some((m) => m.state === 'sent')) this.#begin(c);
    // "wake me": something it left running ends, and it goes on by itself.
    else if (outcome === 'done' && /wake me/i.test(job.run.ask))
      this.#begin(c, 'quick', 0, 'A background job ended: Sleep, then say ready');
  }

  #settle(c: Chat, state: 'idle' | 'stopped'): void {
    Object.assign(c.row, {
      state,
      step: undefined,
      began: undefined,
      queuePlace: undefined,
      at: this.#now(),
      reason: state === 'stopped' ? 'You stopped this. What was done so far is kept.' : undefined,
    });
    c.row.latest = findLast(c.messages, (m) => m.text)?.text ?? '';
    const run = c.runs.at(-1);
    if (state === 'stopped' && run) run.reason = c.row.reason;
  }

  #next(): void {
    while (this.#jobs.size < 3 && this.#queue.length) this.#begin(this.#get(this.#queue.shift()!));
    this.#queue.forEach((id, i) => {
      this.#get(id).row.queuePlace = i + 1;
    });
  }

  /** A finished exchange from before. */
  #past(
    c: Chat,
    ask: string,
    text: string,
    ago: number,
    plan: [StepKind, string, number][] = [],
    more: Partial<RunRow> = {},
    files: Script['files'] = [],
  ): void {
    const at = Date.now() - ago;
    this.#say(c, 'user', ask, { at: at - 20_000, state: 'done' });
    const id = `r${++this.#n}`;
    const secs = plan.reduce((a, s) => a + s[2], 0) || 2;
    let began = at - secs * 1000;
    const run: RunRow = {
      id,
      chat: c.row.id,
      title: c.row.title,
      ask,
      profile: c.row.profile,
      harness: c.row.harness,
      model: c.row.model,
      outcome: 'done',
      began,
      ended: at,
      blocked: 0,
      files: files.map((f) => f.path),
      steps: plan.length,
      usage: {
        input: 30_000,
        cacheRead: 12_000,
        cacheWrite: 0,
        output: 1400,
        usd: plan.length ? 0.42 : 0.01,
        estimated: false,
      },
      ...more,
    };
    c.runs.push(run);
    plan.forEach(([kind, label, s], i) => {
      const changed = kind === 'change' ? files.find((f) => label.includes(f.path)) : undefined;
      c.steps.push({
        id: `${id}-${i}`,
        key: `${id}-${i}`,
        run: id,
        rev: ++this.#rev,
        kind,
        label,
        state: 'done',
        began,
        ended: began + s * 1000,
        trimmed: false,
        cut: false,
        command: kind === 'run' ? 'npm test' : undefined,
        output: kind === 'run' ? 'All 48 tests passed' : undefined,
        files: changed ? [changed] : undefined,
      });
      began += s * 1000;
    });
    this.#say(c, 'ai', text, { run: id, harness: c.row.harness, at });
    c.row.at = at;
  }

  #seed(mode: Mode): void {
    const make = (row: Partial<ChatRow> & { id: string; title: string }) => {
      const c = this.#chat(row);
      this.#chats.push(c);
      return c;
    };
    const invoice = make({
      id: 'invoice',
      title: 'Invoice totals are off',
      folder: '~/Code/ledger',
    });
    this.#past(
      invoice,
      'Morning! Are you connected to my Mac?',
      'Yes, and everything is ready. What are we doing today?',
      4 * 60_000,
    );
    this.#past(
      invoice,
      'Some invoices are one cent too high since yesterday. The code is in ~/Code/ledger. Find out why and fix it.',
      `Fixed. Tax was rounded on **every line** and then again on the **total**, so some invoices ended up a cent too high.\n\nIt is now rounded once, at the end:\n\n${CODE}\n\nTwo invoices went out with the wrong total:\n\n- \`1042\`, sent yesterday at 18:20\n- \`1047\`, sent yesterday at 21:05\n\nAll 48 tests pass. I have not committed anything.`,
      3 * 60_000,
      [
        ['read', 'Read totals.ts', 1],
        ['run', 'Ran the tests, 2 failed', 9],
        ['think', 'Thought about it', 21],
        ['change', 'Edited totals.ts', 2],
        ['change', 'Edited totals.test.ts', 3],
        ['run', 'Ran the tests, all 48 passed', 9],
      ],
      {},
      [
        {
          path: 'totals.ts',
          added: 3,
          removed: 5,
          diff: ' const sum = ...\n- lines.map(l => round(l.net * rate))\n+ round(sum(lines.map(l => l.net)) * rate)',
        },
        { path: 'totals.test.ts', added: 12, removed: 0, diff: '+first lines of the new version' },
      ],
    );
    this.#past(
      invoice,
      'Nice, thank you.',
      'Any time. Shall I write a short note to those two customers?',
      2 * 60_000,
    );

    const page = make({
      id: 'page',
      title: 'A page for my reading list',
      profile: 'codex',
      harness: 'codex',
      model: 'GPT 6 Luna',
      chosen: 'GPT 6 Luna',
    });
    const disk = make({
      id: 'disk',
      title: 'Why is the disk full?',
      profile: 'command',
      harness: 'commandCode',
      model: 'DeepSeek V4.1 Flash',
      chosen: 'DeepSeek V4.1 Flash',
      folder: '~/Lemnos',
    });
    const photos = make({
      id: 'photos',
      title: 'Rename the Lisbon photos',
      folder: '~/Pictures/Lisbon',
    });
    this.#past(
      photos,
      'Rename the photos in Pictures/Lisbon by the day and time they were taken.',
      'All 214 photos are renamed, for example `2026-10-04 18.22.jpg`.\n\nThe originals are safe in **Pictures/Lisbon originals**. Three photos had no date inside, so I used the date of the file.',
      2 * 3_600_000,
      [
        ['read', 'Looked through 214 photos', 12],
        ['run', 'Made a backup', 20],
        ['run', 'Renamed 214 photos', 31],
      ],
    );
    photos.row.unread = true;
    const recipes = make({
      id: 'recipes',
      title: 'Sort the recipe folder',
      profile: 'codex',
      harness: 'codex',
      model: 'GPT 6 Luna',
      chosen: 'GPT 6 Luna',
    });
    const resets = new Date().setHours(23, 0, 0, 0);
    const reason =
      'Codex reached its usage limit. It resets at 23:00. What was done so far is kept.';
    this.#past(
      recipes,
      'Sort my recipes into folders by meal.',
      'I sorted 31 of 86 recipes.',
      DAY,
      [
        ['read', 'Read 86 recipes', 9],
        ['run', 'Moved 31 recipes', 6],
      ],
      { outcome: 'limited', reason, usage: undefined },
    );
    Object.assign(recipes.row, { state: 'limited', resetsAt: resets, reason });
    const notes = make({ id: 'notes', title: 'Notes from the talk' });
    this.#past(
      notes,
      'Turn talk.txt into one page of notes.',
      'Done, in `notes.md`. It has six points, each with the example the speaker used.',
      4 * DAY,
      [
        ['read', 'Read talk.txt', 1],
        ['change', 'Wrote notes.md', 5],
      ],
      {},
      [added('notes.md', 31)],
    );

    const ask = (c: Chat, text: string) => this.#say(c, 'user', text);
    ask(page, 'Make a simple web page from books.csv, newest first.');
    ask(disk, 'What is using the most space on this Mac? Do not delete anything.');
    if (mode === 'quiet' || mode === 'away' || mode === 'error') {
      for (const [c, name] of [
        [page, 'page'],
        [disk, 'disk'],
      ] as const) {
        this.#begin(c, name);
        this.tick(40, false);
        c.row.unread = false;
        c.row.at = Date.now() - (name === 'page' ? 30_000 : 45_000);
      }
    } else {
      if (mode !== 'chat') {
        ask(invoice, 'Yes please, one for each. Keep them short and kind.');
        this.#begin(invoice, 'notes', 1);
      }
      this.#begin(page, 'page', 1);
      this.#begin(disk, 'disk');
      invoice.row.at = Date.now();
      page.row.at = Date.now() - 1;
      disk.row.at = Date.now() - 2;
    }
    if (mode === 'asks') {
      const breakfast = make({ id: 'breakfast', title: 'Plan the team breakfast' });
      this.#past(breakfast, 'Who is in next week?', 'Nine on Tuesday, twelve on Thursday.', 60_000);
      ask(breakfast, 'Plan a breakfast for the team next week and write down the order.');
      this.#end(this.#get('disk'), 'done');
      this.#begin(breakfast, 'breakfast');
      this.tick(4, false);
    }
    if (mode === 'states') {
      const queued = make({ id: 'queued', title: 'Tidy the Downloads folder' });
      ask(queued, 'Tidy the files in my Downloads folder');
      this.#begin(queued);
      this.#next();
      const many = make({ id: 'many', title: 'Rebuild the search index' });
      this.#past(
        many,
        'Rebuild the search index.',
        'The index is rebuilt.',
        3 * DAY,
        Array.from(
          { length: 450 },
          (_, i) => ['run', `Indexed batch ${i + 1}`, 1] as [StepKind, string, number],
        ),
      );
      many.steps.at(-1)!.output = `first line\n${'indexed one more file\n'.repeat(200)}last line`;
      const held = make({ id: 'unsent', title: 'Write the weekly summary', state: 'failed' });
      this.#past(held, 'Write the weekly summary.', 'I could not start.', 2 * DAY, [], {
        outcome: 'failed',
        reason: 'Codex is signed out on your Mac.',
      });
      this.#say(held, 'user', 'Please try once more, with the new numbers.');
      Object.assign(held.row, { state: 'failed', reason: 'Codex is signed out on your Mac.' });
      const long = make({
        id: 'long',
        title:
          'Explain why the nightly export of every customer invoice to the accountant keeps failing on the first day of each month',
      });
      this.#past(
        long,
        `${'Averylongwordwithoutanyspaces'.repeat(6)} <img src=x onerror=alert(1)>`,
        `## What I found\n\nThe export runs before the month is closed. [The guide](https://example.org/guide) says to wait.\n\n1. Close the month\n2. Run the export\n\n\`\`\`\n${'a very long line of code '.repeat(12)}\n\`\`\``,
        3 * DAY,
      );
      for (const [id, title, state, reason] of [
        ['failed', 'Update the site footer', 'failed', 'Codex is signed out on your Mac.'],
        ['cut', 'Back up the photos', 'interrupted', 'Lemnos closed while this was running.'],
        [
          'held',
          'Convert the logs to CSV',
          'stopped',
          'You stopped this. What was done so far is kept.',
        ],
      ] as const) {
        const c = make({ id, title });
        this.#past(c, `${title}.`, 'I started on it.', 2 * DAY, [['read', 'Read the folder', 2]], {
          outcome: state,
          reason,
        });
        Object.assign(c.row, { state, reason });
      }
      const waiting = make({
        id: 'waiting',
        title: 'Check links on the site',
        profile: 'codex',
        harness: 'codex',
      });
      this.#past(waiting, 'Check the links on my site.', 'I checked the first half.', DAY, [], {
        outcome: 'limited',
        reason: 'Codex reached its usage limit.',
      });
      Object.assign(waiting.row, { state: 'waiting', resetsAt: resets });
    }
  }
}
