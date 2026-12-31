# Companions use a live link, not sync

A companion asks the engine for everything and the engine makes every change; the companion keeps only a read-only saved copy of what it last saw. There is one engine by definition, and a module then works on every companion without code of its own.

Only the companion connects. The Android app proves the Mac by a key learned at pairing and tries the addresses it knows (Wi-Fi, the `.local` name, Tailscale). A browser cannot hold a key that way, so it uses the Mac's Tailscale HTTPS address and needs Tailscale.

## Considered options

- **Two-way sync**: rejected. Every module would need merge rules, deletion markers and conflicts, and a phone still could not do the work.
- **Queueing changes made while the engine is unreachable**: left out for now. A message sent hours late may no longer be meant.
- **Finding the Mac by searching the network**: rejected. Many routers block it, macOS and Android ask permission for it, and the pairing code already carries the addresses.
- **Plain HTTP on home Wi-Fi for browsers**: rejected. Chats would be readable on the network, and iPadOS trusts no certificate for a home address.

## Consequences

- While the Mac is asleep or Lemnos is closed, companions can only read their saved copy. Lemnos does not keep the Mac awake.
- A lost device keeps its saved copy until it next reaches the Mac (and its access until it is removed, ADR 0003).
- A change whose answer is lost is asked for again under the same number, and the engine performs it at most once.
