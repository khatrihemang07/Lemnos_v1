# Lemnos design guide

The written form of the approved prototype, `design/reference/index.html` (Mac and Android side by side). Where the two differ, the prototype wins. Colours live in `design/reference/app/theme.css`. Approved 31 December 2026.

## Character

A workshop with one lamp. The lamp is your attention: a slim amber caret and a brighter surface mark where you are, and glide there. Character comes from that light, exact alignment, quick motion and few, sure words ("Paused, needs another AI"). Never a mascot, illustration, gradient, glass or loud colour.

- Everything is fully readable. Text never fades with distance. One exception: a conversation ends softly in its last few pixels above the message box.
- Amber is for where you are, the main action and live work. Red only for trouble, green only for good news. One colour per AI, in charts only.
- The AI stays quiet: never in Home's rows, softly beside the input.
- Clear before clever: every action has a visible way. Keys show on the selected item, and everywhere while Option is held.

## One frame (Mac)

| Rule | Value |
|---|---|
| Side margin | 4% of the window, 24 to 72 px |
| Content width | up to 1520 px, centred, the same on every page |
| Title | text top at 28 px, 28/36 px, weight 600; the page's tools at its right end |
| Content starts | 88 px |
| List column | 280 px, 220 to 440 by dragging, shared by Chat, Activity and Settings; then a 40 px gap |
| Reading width | 80 characters, tables and code the full width; Settings rows 760 px |

- Text shares one left edge on every page. Highlights grow outwards by 12 px, so text never moves.
- Wide windows add a column, they do not stretch lines: Home the latest words, Chat "What it did", Activity every step beside the findings, Analysis the comparison beside the chart.
- Chat's top row (Chats, New chat, the list button, the title, the state and the panel button) never moves. Hiding the list widens only what is below it: the conversation and message box then begin at the frame's left edge.
- The panel button at the far right mirrors the list button and is always there, dimmed in a new chat (Cmd+Option+B). A wide window shows "What it did" as a column; a narrower one slides it over the chat, under the top row, and the same button closes it.

## One frame (Android)

20 px margins, title text top at 24 px, content at 88 px, inner pages with one 64 px bar (back, title at 64 px, menu). Rows 56 px for one line, 72 px for two. Targets at least 48 px. Scrolling is always native; gestures lock to an axis, follow the finger and have a visible twin. No swiping between modules.

## Type, space, motion

- Hanken Grotesk; JetBrains Mono for code only. Sizes 28, 20, 16, 14, 13, plus Home's input (32 on the Mac, 24 on the phone).
- Multiples of 8 px, 4 only inside controls. Section gap 40, heading to content 12.
- Radii 8, 12, 18. Motion 160 to 260 ms, sheets 320, transforms and opacity only, off under reduced motion. Nothing blinks while work goes on, because it keeps a phone redrawing.
- Words: plain short English, sentence case, no em dashes.

## Screens

- **Home**: one sentence, one line to find or ask, one list: needs you, working, done. Three things a row: task, state in words (once done, what came of it), time. Click or Return opens the chat, Escape comes back to the same row.
- **Chat**: your message is a quiet row the width of the conversation (a faintly lighter ground, same size and colour as the answer), with account, model and time small at its right, under it on the phone; about six lines, then "Show all". Above the answer is the work: while it goes on, every step with its command, the last lines of its output and its thinking; afterwards one line made of the steps' labels, the failed and blocked ones named, time and cost, which opens to the steps. An answer without steps shows time and cost. While an answer fills the view, one thin line at the top holds your message and leads to it. A round, opaque button at the right edge of the conversation (on a phone in the lower right corner), 12 px above the message box, goes to the latest, with a dot when something new came below. The message box is one row (text, AI, Send) and grows upward. Stop is above it.
- **Activity**: only what the AI reported. Blocked and failed steps first when there are any, then the files it named, every step (thinking folded), facts. One Filter button. It never says that no files changed.
- **Analysis**: headings are answers. Cost, which AI, what went wrong. No plan limits.
- **Settings**: sections that show their state. AI lists profiles.
- **Modules**: a floating dock, or a labelled rail by choice; a bottom bar on Android.

## Keyboard and right click (Mac)

Type anywhere on Home to find or ask. `@` chooses who answers: harnesses across the top (left and right), and below, every model of every account of one (up and down); typing finds across all. Up and down move, left and right go between list and details, Return opens, Cmd+Return starts a new chat with the words typed on Home even when they found one (with none typed it gives a stuck chat to another AI), Escape goes back, Cmd+1 to 5 change module, Cmd+K jumps, Cmd+B hides the chat list. Right click opens a real system menu on every item; text fields keep the system's own.

## A steady line, and room used (v1.2.0)

A working chat keeps its last step's words until the next step begins, and they change at most every 3 seconds.

The opened Home row has the whole title over the width with the time at its right. Below: the state where it is not done, the question only where it says more than the title, up to three lines of the answer, then one quiet line (account, model, time, steps, cost) with the buttons at its right. The chat is read once the selection rests. Closed rows share one title column, as wide as the titles need.

Beside the AI on Home stands the work folder, ~/Lemnos unless another is chosen. "Default" is the first model of every account, with "as in the terminal".

"/" at the start of a message opens the chosen AI's skills, below or above the box, never over it. On a phone a "/" button opens the same list.

## Tools stay open (v1.3.0)

A question from the AI stands at the end of the conversation, not as a card: its header, the question, the choices as rows whose highlight grows outwards, a line for your own words, then Answer. Numbers choose and Return answers on the Mac; rows are at least 48 px on a phone. Answered, it is one quiet line, "Tea or coffee? Coffee". While it waits the chat says "It has a question" and counts as needing you.

A message sent while it works stands where it was said, after the steps so far, with "Sent, it will see this at its next step" under it, or "Waits until this is done". The button says Send, and Send next only where it has to wait.

An open tool at rest shows one quiet word, "Open", after the state. It says what it means and offers Close, which is also in the chat's menu and in Cmd+K. Lists do not show it.

A stopped chat whose AI left commands running says so in one quiet line below what was done, "1 command is still running", with "End it" beside it. It goes by itself when they end.

Work the AI begins by itself stands under one quiet line saying why ("A background job ended: ..."), with no message of yours. A step you stopped says "stopped" in the quiet of the other words, never in red.
