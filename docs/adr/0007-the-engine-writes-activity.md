# The engine writes Activity, modules do not

Every change goes through the engine, so the engine writes the record of changes (`activity.db`) itself: an entry is stored as started before a change runs and completed with its result. If it cannot be stored, the change does not run. A module cannot forget to record what the user asked of it; it adds entries only for what it does by itself.

The same entry holds the number a companion gives each change, so a change whose answer was lost can be asked for again and happens at most once, even across a restart of the Mac.

This is the engine's record. The Activity screen of the Chat module shows runs and steps from `chat.db` (`docs/chat-contract.md`).

## Considered options

- **Each module keeps its own list**: rejected. The lists would differ and depend on every module remembering.
- **Deriving the record from a change log when it is read**: rejected. There is one way in and nothing to merge.

## Consequences

- Entries never hold message bodies, setting values or secrets.
- Removing a module's data removes its entries too, leaving one that says so.
- An undone change keeps its entry, marked as undone.
- A change cut off by a crash stays as not confirmed.
