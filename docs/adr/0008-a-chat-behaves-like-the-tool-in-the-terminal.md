# A chat behaves like the tool in the terminal, and its tool stays open

A chat's tool is started for its first message and kept running for the next ones, as it is in the user's terminal. A message sent while it works goes into that turn where the tool can take it, and a question the tool asks is shown in the chat, on the Mac and the phone. Until now each run started the tool, which left when it had answered: it could not be spoken to in mid-work, and it could not ask.

A tool closes by itself after ten quiet minutes (no turn, no question, nothing it started still running), when more than three would be open (the longest quiet first), with Close in the chat, and when Lemnos quits. None outlives Lemnos; what a crash leaves is ended at the next start. The next message resumes the conversation in a new one.

## Considered options

- **One start for each run**, as before: simplest and lightest on memory, and it behaves unlike the terminal.
- **Keep every chat's tool open**: each takes some hundreds of megabytes, too much for an 8 GB Mac.

## Consequences

- The limit of three in [0004](0004-several-runs-at-once.md) counts turns. A tool that is open and quiet takes no place; a turn that waits for an answer does.
- [0001](0001-rely-on-the-harness.md) holds: where a tool cannot take a message in mid-work, the message waits, and nothing is imitated.
- [0003](0003-paired-devices-have-full-access.md) holds: tools still ask no permission. What they ask is a question about the work, and any paired device may answer it, once.
- Quiet tools use memory until they close.
