# The chat contract

What the harness crate, the chat library, the chat module and the interface agree on. Rust owns these types (serde, camelCase); TypeScript is generated from them. Times are Unix milliseconds. Words follow `GLOSSARY.md`.

## Parts

| Part | Holds |
|---|---|
| `crates/lemnos-harness` | Starts, resumes and stops Claude, Codex and Command Code; one adapter each to `RunEvent`. No Lemnos crate needed. |
| `crates/lemnos-chat` | `chat.db`, the queue, waiting at a limit, hand-over, Activity and Analysis queries. Uses a harness through the trait `Runner`. No Tauri, no `lemnos-core`. |
| `crates/modules/chat` | A thin `Module` over `lemnos-chat` (package `lemnos-chat-module`). Profiles are the engine's AI connections. |
| `crates/lemnos-ai` | `chat_runner`: own addresses as runs that answer only; other harnesses go on to `lemnos-harness`. |
| `ui/src/app` | The screens. |

## Runs

```ts
type Harness = 'claude' | 'codex' | 'commandCode' | 'address'
type ProfileAccess = { harness: Harness; home?: string; tokenFile?: string; url?: string; key?: string }
  // home: another account's settings folder; tokenFile: a file holding a Claude token; url and key: an own AI address
type RunRequest = { profile: ProfileAccess; model?: string; folder: string; session?: string; prompt: string }
type RunEvent =
  | { type: 'session'; id: string }
  | { type: 'sessionMissing' }                          // the session to resume is not there; `ended` follows
  | { type: 'model'; model: string }
  | { type: 'text'; text: string }                       // added words of the answer
  | { type: 'answer'; text: string }                     // a finished message, replaces its added words
  | { type: 'step'; step: StepReport }                   // begun; the same key again updates or ends it
  | { type: 'usage'; usage: Usage }                      // the run so far, not what was added
  | { type: 'limit'; resetsAt?: number }
  | { type: 'ended'; outcome: 'done' | 'failed' | 'stopped'; reason?: string }   // exactly once, last
type StepReport = { key: string; parent?: string; kind: StepKind; label: string; state: StepState
  command?: string; output?: string; exitCode?: number; files?: FileChange[]; links?: Link[]; thinking?: string; reason?: string }
type StepKind = 'think' | 'read' | 'change' | 'run' | 'web' | 'helper' | 'plan' | 'other'
type StepState = 'working' | 'done' | 'failed' | 'blocked'
type FileChange = { path: string; added?: number; removed?: number; diff?: string }
type Link = { title: string; url: string }
type Usage = { input: number; cacheRead: number; cacheWrite: number; output: number; usd?: number; estimated: boolean }
```

`Runner::start(request, on_event) -> handle`; `handle.stop()` ends every process the run started. A run that ends by itself leaves what it started running, such as a dev server; stopping or deleting the chat and quitting end that too. The prompt goes in on standard input. Unknown or broken lines are skipped. A file is listed only if the harness named it.

## Queries, `module_query('chat', name, input)`

| Name | Input | Answer |
|---|---|---|
| `list` | `{ archived?: boolean }` | `ChatRow[]`, newest first |
| `chat` | `{ id, after?: number }` | `ChatView`; with `after`, only messages and steps whose `rev` is greater |
| `activity` | `{ filter?, search?, before?: number }` | `{ runs: RunRow[], counts: Record<ActivityFilter, number>, more: boolean }` |
| `run` | `{ id, after?: number }` | `RunView` |
| `analysis` | `{ days: 7 \| 30, harness?: Harness, day?: string }`; with `day`, `harnesses`, `failures` and `longest` are that day's alone | `Analysis` |
| `folders` | `{}` | recent work folders, `string[]`, `~/Lemnos` first |
| `profiles` | `{}` | `{ id, name, harness, models: string[], isDefault }[]` |

```ts
type ChatState = 'idle' | 'queued' | 'working' | 'limited' | 'waiting' | 'failed' | 'stopped' | 'interrupted'
type ChatRow = { id: string; title: string; state: ChatState; unread: boolean; pinned: boolean; archived: boolean
  profile: string; harness: Harness; model?: string; folder: string; latest: string; at: number; began?: number
  step?: string; queuePlace?: number; resetsAt?: number; reason?: string }
type ChatView = { chat: ChatRow; rev: number; messages: Message[]; runs: RunRow[]; steps: Step[] }
type Message = { id: string; rev: number; from: 'user' | 'ai'; text: string; at: number; run?: string; harness?: Harness; state: 'sent' | 'writing' | 'done' }
type Step = StepReport & { id: string; run: string; rev: number; began: number; ended?: number; trimmed: boolean }
type RunRow = { id: string; chat: string; title: string; ask: string; profile: string; harness: Harness; model?: string
  outcome: 'working' | 'done' | 'failed' | 'stopped' | 'limited' | 'interrupted'; reason?: string
  began: number; ended?: number; usage?: Usage; blocked: number; files: string[]; steps: number }
type RunView = { run: RunRow; answer: string; rev: number; steps: Step[] }
type ActivityFilter = 'all' | 'files' | 'commands' | 'web' | 'trouble'
type Analysis = { usd?: number; previousUsd?: number; estimated: boolean; unpriced: number
  days: { day: string; runs: number; byHarness: Partial<Record<Harness, number>> }[]
  harnesses: { harness: Harness; runs: number; finished: number; medianMs?: number; usdPerRun?: number }[]
  failures: { reason: string; runs: number; last: string; byHarness: Partial<Record<Harness, number>> }[]; longest: RunRow[] }
```

A session is resumed only by the profile, harness and account folder that began it. When the harness no longer has it, the same run starts once more by itself with the conversation as text.

`rev` only grows within `chat.db`. Asking again with the highest `rev` held misses nothing.

`Analysis.days[].byHarness` is US dollars; `failures[].byHarness` counts runs, and `failures[].last` is the id of the newest such run. `activity` counts runs, under the search, and `before` is the `began` of the last run held.

## Acts, `module_act('chat', name, input)`

Each answers with an `Outcome`, `{ message, undo }`. The `message` of `send` is the chat's id, and of `export` the file written in `~/Downloads`. `send` runs once per request number, also after a restart, and Activity keeps no message text.

`send { chat?, text, profile?, model?, folder? }` (no `chat` begins one; a `folder` is refused for an existing chat), `stop { chat }`, `stopAll {}`, `carryOn { chat }`, `giveTo { chat, profile, model? }`, `wait { chat }`, `cancelWait { chat }`, `rename { chat, title }`, `pin { chat, on }`, `archive { chat, on }`, `read { chat, on }`, `delete { chat }`, `deleteAll {}`, `export {}`.

A message sent while its chat works is queued behind that run. A message of the user's stays `sent`, with no `run`, or the working run's, until the tool has started (its first event); a run that ends before that leaves it `sent` with no `run`, and it goes with the next `send`, `carryOn` or `giveTo`, once and in order. `stop` holds queued messages: they go with the next `send`, `carryOn` or `giveTo`. A run open when the engine quits becomes `interrupted`. `wait` is refused without `resetsAt`. `read` with `on` marks a chat read. `giveTo` also carries on a chat that is limited, waiting or failed, and runs the held messages of a stopped or interrupted one.
