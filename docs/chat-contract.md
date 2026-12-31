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
type RunRequest = { profile: ProfileAccess; model?: string; folder: string; session?: string; prompt: string; chat?: string }
  // chat: whose tool stays open for its next turn; without it the tool leaves with the run
type Question = { question: string; header?: string; options: { label: string; description?: string }[]; multi: boolean }
type RunEvent =
  | { type: 'processes'; processes: { pid: number; began: string }[] }  // of the run, the tool first
  | { type: 'session'; id: string }
  | { type: 'sessionMissing' }                          // the session to resume is not there; `ended` follows
  | { type: 'model'; model: string }
  | { type: 'text'; text: string }                       // added words of the answer
  | { type: 'answer'; text: string }                     // a finished message, replaces its added words
  | { type: 'step'; step: StepReport }                   // begun; the same key again updates or ends it
  | { type: 'usage'; usage: Usage }                      // the run so far, not what was added
  | { type: 'limit'; resetsAt?: number }
  | { type: 'took'; id: string }                        // a message given with `say` was taken in
  | { type: 'asked'; id: string; questions: Question[] }  // it waits for `answer`
  | { type: 'askEnded'; id: string }                    // no longer open
  | { type: 'ended'; outcome: 'done' | 'failed' | 'stopped'; reason?: string }   // exactly once, last
type StepReport = { key: string; parent?: string; kind: StepKind; label: string; state: StepState
  command?: string; output?: string; exitCode?: number; files?: FileChange[]; links?: Link[]; thinking?: string; reason?: string }
type StepKind = 'think' | 'read' | 'change' | 'run' | 'web' | 'helper' | 'plan' | 'other'
type StepState = 'working' | 'done' | 'failed' | 'blocked'
type FileChange = { path: string; added?: number; removed?: number; diff?: string }
type Link = { title: string; url: string }
type Usage = { input: number; cacheRead: number; cacheWrite: number; output: number; usd?: number; estimated: boolean }
```

`Runner::watch_turns(offered)` hands over each turn a kept-open tool begins by itself, as when something it left running ends: `OwnTurn { chat, why, handle }`, answered with where its events go, or nothing when the chat already has a run. Only Claude does this.

`Runner::start(request, on_event) -> handle`; `handle.stop()` ends every process the run started. A run that ends by itself leaves what it started running, such as a dev server; stopping or deleting the chat and quitting end that too. `end_left_over(processes)` ends what an engine that crashed left running: only processes whose start time still matches, with their children. The library calls it for each run that was open, before anything runs. Runs and skill listings get the login shell's variables over the app's own, read once with the search path (10 s at most for each of two tries), begun behind the launch. The shell is started without the app's own `CLAUDE*` and `AI_AGENT`, so nothing of a surrounding session leaks in; what it then reports is the user's own and is passed on, except what would choose another account of Codex or Command Code. A profile with an account of its own also loses everything that would choose another account or provider (`CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_OAUTH_TOKEN`, `CLAUDE_CODE_USE_*`, the `ANTHROPIC_*` credentials). The prompt goes in on standard input. Unknown or broken lines are skipped. A file is listed only if the harness named it.

### Tools that stay open

`handle.say(text, id) -> bool`: true when the turn under way may take the message in, which `took` then confirms; the run does not end before the turn that holds it has. `handle.answer(questionId, answers) -> bool`, one list for each question; false when it is no longer open. `handle.stop()` interrupts the turn and leaves the tool open. `Runner::open()` are the chats whose tool is open, `close(chat)` closes one that is idle or whose turn was asked to stop, `close_all()` blocks until all are gone (quitting, within its patience), `watch_open` tells of changes and `open_processes()` gives what each open tool runs. The library stores those at every change and hands each to `end_left_over` at the next start, as idle tools belong to no run. A tool closes by itself after 10 minutes without a turn, a question or a running child process, and when more than 3 would be open. Each chat has its own tool process, and of idle Codex servers only the latest stays. A prompt that was written to a tool is never given to another; only a tool that did not start or ready itself leaves the turn to a one-shot run. See `docs/adr/0008`.

## Queries, `module_query('chat', name, input)`

| Name | Input | Answer |
|---|---|---|
| `list` | `{ archived?: boolean }` | `ChatRow[]`, newest first |
| `chat` | `{ id, after?: number, before?: string }` | `ChatView`; see "Long chats" |
| `activity` | `{ filter?, search?, before?: number }` | `{ runs: RunRow[], counts: Record<ActivityFilter, number>, more: boolean }` |
| `run` | `{ id, after?: number, before?: string }` | `RunView`; see "Long chats" |
| `step` | `{ id }` | `Step`, whole |
| `message` | `{ id }` | `Message`, whole |
| `analysis` | `{ days: 7 \| 30, harness?: Harness, day?: string }`; with `day`, `harnesses`, `failures` and `longest` are that day's alone | `Analysis` |
| `ended` | `{}` | `{ runs: RunRow[], asking: { id, chat, title, at }[] }`: runs at work, then the 50 that ended last, and the questions that wait. For the hosts' notices; the interface does not ask it |
| `folders` | `{}` | recent work folders, `string[]`, `~/Lemnos` first |
| `profiles` | `{}` | `{ id, name, harness, models: string[], defaultModel?: string, isDefault }[]` |
| `skills` | `{ profile, folder?: string }` | `Skill[] \| null`, `{ name, description }`; see "Skills" |
| `terminalCommand` | `{ chat }` | `string`; see "Continue in terminal" |

`profiles.models` is what each connection last listed: looked up at every launch, kept on the Mac so that it is there at once, and followed by the change signal when it differs. A tool that is slow or fails leaves the list as it was.

```ts
type ChatState = 'idle' | 'queued' | 'working' | 'limited' | 'waiting' | 'failed' | 'stopped' | 'interrupted'
type ChatRow = { id: string; title: string; state: ChatState; unread: boolean; pinned: boolean; archived: boolean
  profile: string; harness: Harness; model?: string; chosen?: string; folder: string; latest: string; at: number; began?: number
  step?: string; stepsWorking: number; queuePlace?: number; resetsAt?: number; reason?: string
  open: boolean; running: number; asks?: { id: string; questions: Question[] } }
type ChatView = { chat: ChatRow; rev: number; messages: Message[]; runs: RunRow[]; steps: Step[]; older: boolean; olderMessages: boolean; more: boolean }
type Message = { id: string; rev: number; from: 'user' | 'ai'; text: string; at: number; run?: string; harness?: Harness; state: 'sent' | 'writing' | 'done'; cut: boolean }
type Step = StepReport & { id: string; run: string; rev: number; began: number; ended?: number; trimmed: boolean; cut: boolean }
type RunRow = { id: string; chat: string; title: string; ask: string; profile: string; harness: Harness; model?: string
  outcome: 'working' | 'done' | 'failed' | 'stopped' | 'limited' | 'interrupted'; reason?: string
  why?: string   // what woke the tool: it began this run itself, with no message; `ask` says the same
  began: number; ended?: number; usage?: Usage; blocked: number; files: string[]; steps: number }
type RunView = { run: RunRow; answer: string; rev: number; steps: Step[]; older: boolean; more: boolean }
type ActivityFilter = 'all' | 'files' | 'commands' | 'web' | 'trouble'
type Analysis = { usd?: number; previousUsd?: number; estimated: boolean; unpriced: number
  days: { day: string; runs: number; byHarness: Partial<Record<Harness, number>>
    runsBy: Partial<Record<Harness, number>>; unpricedBy: Partial<Record<Harness, number>> }[]
  harnesses: { harness: Harness; profile: string; runs: number; finished: number; medianMs?: number; usdPerRun?: number }[]
  failures: { reason: string; runs: number; last: string; byHarness: Partial<Record<Harness, number>> }[]; longest: RunRow[] }
```

A session is resumed only by the profile, harness and account folder that began it. When the harness no longer has it, the same run starts once more by itself with the conversation as text.

`stepsWorking` counts the steps now at work; `step` names the one of them that began first.

`rev` only grows within `chat.db`. Asking again with the highest `rev` held misses nothing; only the answer's own `rev` counts, not a step's or a message's.

### Long chats

An answer of `chat` holds at most 100 messages and 200 steps, fewer when they are large, each in the order made. One of `run` holds at most 200 steps.

- Without `after` or `before`: the newest messages and steps. `olderMessages: true` and `older: true` say there are earlier ones.
- With `before` a message id (the first held): the messages before it and `olderMessages`; no steps. With a step id: the steps before it and `older`; no messages. In both, `rev` is 0.
- With `after`: what changed since that `rev`, longest changed first. `more: true` says to ask again at once with `after` the `rev` answered.

`runs` holds only the runs of what is in the answer (and those begun within its span) plus the chat's latest, so merge them by id. In lists a run's `ask` is its first and last kilobyte and `files` at most 50; `run` gives them whole.

In these answers a message over 16 KiB is its beginning and end, and `cut: true` says so; `message` gives the whole. A step's output, thinking and diffs are likewise a few KiB together, long commands, file lists and links are shortened, and `step` gives the whole of what is kept. Kept of one message: 1 MiB (a longer one typed is refused). Of one step: 32 KiB of output and of thinking, 64 KiB of diffs, 200 files.

### Search

`activity`'s `search` looks in titles, requests and file names, and from three characters also in answers and in what steps were: their names, commands and links. It does not look in output, thinking or diffs. An answer is found once its run has ended.

What is deleted or trimmed also leaves the disk, a piece at a time.

`Analysis.harnesses` has one entry for each account (profile) that ran. `Analysis.days[].byHarness` is US dollars, of the runs that gave a cost; `runsBy` counts that day's runs and `unpricedBy` those with none; `failures[].byHarness` counts runs, and `failures[].last` is the id of the newest such run. `activity` counts runs, under the search, and `before` is the `began` of the last run held.

At first launch the engine makes one profile for each harness installed (named Claude, Codex, Command Code, each with this Mac's sign-in; Claude is the default if present, else the first), in the background, so `profiles` may be empty for a few seconds and the change signal follows. It is done once: a removed profile does not come back. The Sandbox keeps its invented ones.

The default folder, `~/Lemnos`, is made when it is needed, also when `send` names it. Any other folder that is not there is refused; a chat whose folder has gone fails with a reason that names it, and its message stays waiting.

## Skills

`skills` lists what the profile's tool offers in `folder` (`~/Lemnos` when absent), asked of the tool itself, with no AI and nothing of the plan: Claude by `initialize` over `stream-json` (its terminal-only commands left out), Codex by `skills/list` of `codex app-server`, Command Code by `cmd skills list`. It answers at once: `null` while the first listing is under way (the change signal follows, also when it failed, after which the answer is `[]`), else what is kept in `ai-skills.json` (by connection and folder, the newest 40 lists), lists again behind the answer, one listing at a time for each and not twice within 20 s, and gives the change signal when the list differs. An own address, or a tool that cannot say, answers `[]`: known to have none.

`send` with `skill`, the bare name, takes a `text` that begins `/name`, which is what is stored and shown. The tool is given `/name words` (Claude, Command Code) or `$name words` (Codex) at the very start of the prompt; in a run without a session, the earlier work follows it. Such a message is its own run, never joined with other waiting ones. Without `skill`, text goes exactly as typed. When a run that left messages for a later one fails before the tool had its own, all of them wait, as at a limit.

## Continue in terminal

`terminalCommand` is one line for fish, zsh or bash: `cd <folder> && …` resuming the chat's session with full access as the chat's profile. A token file is named and read by the line itself (`"$(cat <file>)"`), never copied into it; an account folder is given as `CLAUDE_CONFIG_DIR` or `CODEX_HOME`; variables that would choose another account are unset. It is refused with a sentence when the chat has no session yet, its AI has no terminal, or its AI uses a key, which is never copied.

## Acts, `module_act('chat', name, input)`

Each answers with an `Outcome`, `{ message, undo }`. The `message` of `send` is the chat's id, and of `export` the file written in `~/Downloads`. `send` runs once per request number, also after a restart, and Activity keeps no message text.

`send { chat?, text, skill?, profile?, model?, folder? }` (no `chat` begins one; a `folder` is refused for an existing chat), `answer { chat, id, answers: string[][] }`, `close { chat }`, `stop { chat }`, `stopAll {}`, `carryOn { chat }`, `giveTo { chat, profile, model? }`, `wait { chat }`, `cancelWait { chat }`, `rename { chat, title }`, `pin { chat, on }`, `archive { chat, on }`, `read { chat, on }`, `delete { chat }`, `deleteAll {}`, `export {}`.

`ChatRow.model` is for showing (the one picked, else the one the last run reported); `ChatRow.chosen` is only the one picked. `model` in an act is absent unless the user picked one, and then no model flag is passed, so the tool's own default applies (a model set for the connection in Settings counts as picked). In `send`, a `profile` without a `model` goes back to that default; without both, the chat keeps its model.

A message sent while its chat works is offered to the run with `say`; if it is not taken, it is queued behind that run (see "Mid-work and questions"). A message of the user's stays `sent`, with no `run`, or the working run's, until the tool has started (its first event); a run that ends before that leaves it `sent` with no `run`, and it goes with the next `send`, `carryOn` or `giveTo`, once and in order. `stop` holds queued messages: they go with the next `send`, `carryOn` or `giveTo`. A run open when the engine quits becomes `interrupted`. `wait` is refused without `resetsAt`. `read` with `on` marks a chat read. `giveTo` also carries on a chat that is limited, waiting or failed, and runs the held messages of a stopped or interrupted one.

## Mid-work and questions

**A message to a working chat** is offered with `say` only when nothing waits ahead of it, it has no skill, it asks for the model the run has, and the tool has already said something. It is offered once, and only while still waiting. A `took` ends the answer being written, and later words begin a new message. Accepted: its `run` is the working run, `at` is when it was sent (later than the run's `began`) and `state` is `sent` until `took`, then `done`. Order a run's messages and steps by `at` and `began`. If the run ends without `took`, the message leaves that run and waits like any other (`sent`, no `run`) for the next one. Not accepted: it waits.

**A question** sets `ChatRow.asks` (the oldest open one); `state` stays `working`, and the chat needs the user: notices say "It has a question", under the "needs you" switch. It takes a place among the three runs, as any turn does. `answer` works once: a second answer is refused with "That question has already been answered.", one that closed otherwise with "That question is no longer open." Each list holds at least one non-empty answer, exactly one unless `multi`; free words are always allowed.

When a question ends, the run gets one step for each of its questions, and none before: `kind` `other`, `key` `ask:<askId>:<n>` (n from 0), `state` `done`, `label` the question followed by the answers joined with ", ", for example "Tea or coffee? Coffee", or by "Not answered" (stopped, withdrawn, run ended or Lemnos quit). Activity shows these steps.

**A turn of the tool's own** is a run like any other (notices, unread, Activity, Analysis, Stop, questions, a crash), with no message and `RunRow.why` such as "A background job ended: <the job's description>", which the interface shows as one quiet line above it. It begins only while its chat has no run, takes a place among the runs at once, and leaves waiting chats to wait. A message sent during it goes into it as into any run, or waits. If the tool goes on by itself while a message of ours is already with it, that work is part of that message's run. A chat at a limit or waiting for its reset is so again after such a run, unless it was stopped.

**A step a Stop ended** is `failed`, also where the tool calls it completed (Command Code); in a stopped run the interface says "stopped", quietly. Steps finished before stay `done`.

**Closing.** `close` is refused while the chat works. Deleting a chat, giving it to another profile and archiving it close its tool; `stop` does not. `archive` with `on` is refused while the chat works (also while it asks) or is queued. `Runner::close` leaves alone a tool with a turn under way that was not asked to stop, so a late close never ends a newer turn; to close a working one, stop its handle first. `ChatRow.open` says whether it is open.

**Commands left running.** A Stop in Command Code or Claude ends the turn, not a command the tool already put in the background; Command Code's own terminal does the same. `ChatRow.running` (from `Runner::running`) counts those of a chat at rest: a process with all it started is one, the tool's own servers are none, and it is 0 while the chat works. A stopped chat says "1 command is still running" with "End it", which is `close`: they go with the tool, and the next message opens it again.
