# Lemnos

Lemnos gives the AI tools on a Mac real work, from the Mac, an Android phone or a browser.

## Language

### Work

**Chat**:
A lasting conversation with AI about one piece of work, with one work folder for its whole life.
_Avoid_: Task, thread, session

**Message**:
What the user or the AI said in a chat.

**Run**:
One stretch of work by an AI, from a message being taken up (or from the tool going on by itself, as when a background job ends) until it finishes, fails, is stopped or pauses. A message the tool takes in during it is part of it.
_Avoid_: Job, task

**Step**:
One thing a harness reported doing in a run, such as a command, an edit or a thought.
_Avoid_: Event, action

**Work folder**:
The folder a chat's runs start in, chosen when the chat begins and never changed.
_Avoid_: Workspace, project

**Hand-over**:
Giving a chat to another profile, which receives the conversation and reported steps as text.
_Avoid_: Transfer, switch

### AI

**Harness**:
A command-line AI tool that does the work and reports its steps: Claude, Codex or Command Code.
_Avoid_: Agent, runner

**Profile**:
One account with one harness, or one own AI address, with the models it offers.
_Avoid_: Connection, account

**Limit**:
The point where a profile's plan allows no more work until a reset.
_Avoid_: Quota, rate limit

### Devices

**Engine**:
The Mac's Lemnos, which holds the only true copy and does all the work.
_Avoid_: Server, host

**Companion**:
A paired phone or browser that shows and controls the engine's work.
_Avoid_: Client, remote

### Added in v1.2.0

**Skill**:
A named way of working that a harness already has, started by writing "/name" first in a message.
_Avoid_: Command, plugin

**Work line**:
The one line above an answer that says what was done, how long it took and what it cost.
_Avoid_: Summary, footer

**Mac access**:
What macOS lets Lemnos, and so every AI run, reach: files, other apps and the screen.
_Avoid_: Permissions

### Added in v1.3.0

**Open tool**:
A chat's harness kept running between runs, so that the next message goes straight to it.
_Avoid_: Session, process, live connection

**Question**:
Something a harness asks the user during a run, with choices or free words as the answer.
_Avoid_: Prompt, permission request

**Needs you**:
A chat that waits for the user: a question, a limit or an interruption.
_Avoid_: Blocked, pending
