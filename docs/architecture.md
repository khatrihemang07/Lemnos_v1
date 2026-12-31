# Architecture

Read `GLOSSARY.md` and `docs/adr/` first. Rust owns data and rules; the interface renders and calls.

## Crates

| Crate | Holds |
|---|---|
| `crates/lemnos-core` | `Engine`, the `Module` contract, settings, Activity, the AI record, API dispatch. No Tauri (ADR 0005). |
| `crates/lemnos-link` | The companion link: the engine side (`Link`) and the companion side (`Companion`). No Tauri. |
| `crates/lemnos-ai` | Reaches AI for the engine: command-line tools, OpenAI-compatible endpoints and saved API keys. |
| `crates/modules/<id>` | One module each. Depends on `lemnos-core` and nothing else of Lemnos's. Today there is `chat`, which lists no chats yet. |
| `crates/lemnos-sandbox` | Invented data and the `serve` dev server, with a `Link` in front. Never in a production build. |
| `src-tauri` | The Tauri hosts, Mac and Android: window, menus, menu bar icon, the commands the interface calls. |

The planned harness and chat crates are described in `docs/chat-contract.md`.

## Modules

A module implements `Module` and is registered in one list (`src-tauri/src/host.rs`, and the Sandbox's own). Modules never import each other.

- `manifest()`: id, name, description, prerequisites, setting definitions, contract, AI purposes, actions Activity does not record, and whether undo tokens survive a restart.
- `start(ctx)` / `stop()`: when turned on or off, and at launch and quit. `ctx` gives the module its data folder (`modules/<id>` in the app's data folder), its settings, AI, and ways to say "I changed" and to record what it did by itself.
- `home()`, `query(name, input)`, `act(name, input)`, `undo(token)`.

`Engine` is the only public entry. A module that fails or panics is marked failed with a readable reason and the others carry on, so release builds unwind.

## Launch and changes

`Engine::open` or `open_with_ai` returns with every module off; the host builds the window and the link, then calls `start_modules` on a thread of its own. Until then whatever needs a module waits; settings, Activity and AI do not.

`Engine::on_change` says `Touched::Module(id)` or `Touched::Everything`. The host puts a burst together, gives it to `Link::changed` for companions and to the interface as the event `engine-changed`. While the Mac's window is closed or minimised the event is held back (`src-tauri/src/held.rs`).

## One API

`lemnos_core::api::dispatch(engine, caller, method, params)` is the whole API; `METHODS` beside it lists every method. A `Caller` says who is asking. Device methods are answered by `Link::dispatch`, which passes the rest to core.

| Who | How a call reaches the engine |
|---|---|
| The Mac's window | Tauri command `call`, then `Link::dispatch` |
| A paired phone | Tauri command `call` on the phone, `Companion::call`, TLS to the Mac, `POST /call` |
| A paired browser | `POST /call` over Tailscale HTTPS, to a listener on 127.0.0.1 |
| The dev server | `POST /call` on 127.0.0.1, then `Link::dispatch` |

Errors are `{ code, message, details? }`; `message` is written for the user.

## Activity

The engine writes it (ADR 0007), to `activity.db` (SQLite). Reading and layout-only settings are not recorded. A companion's request number is kept with its entry, so a change asked for twice runs once. A database that cannot be read is moved aside and the user is told.

## Contracts

Companions and the Mac are updated separately. `make bindings` writes, for the API and for each module, a hash of its generated TypeScript into `contracts.rs` and the interface. A device whose own differs says so instead of showing data it may misread. A test fails when the files are stale.

## AI

Connections and the default belong to the engine, in the `[ai]` table of the settings file. Core knows only the `AiRunner` trait; `lemnos-ai` implements it and the host passes it to `Engine::open_with_ai`. A module asks with `ctx.ai().ask(request, done)`, which returns at once; never wait for it inside `act` or `query`.

Every request says what the AI may do (`AiAccess`). `Full` runs a tool with its permission prompts off. `Answer` gives it no tools and an empty folder, for text written by someone else. A `Full` request may name `bounds`, which only Claude can be held to. `access` in `crates/lemnos-ai/src/tools.rs` is the one place that says how, and `tests/access.rs` checks it against the installed tools. Chat runs are to have full access (ADR 0003), at most three at once (ADR 0004).

Keys are owner-only files on the engine. No API answer, log or record holds a key or token. `ai.db` keeps one row per request, with counts and costs but no prompt or answer text; a request still open at launch was interrupted.

## Platforms and interface

The same app is built for macOS and Android. Only the Mac is the engine; the production Android app is a companion. `EngineInfo.platform` describes the engine, while layout and keys follow the device the interface runs on.

`ui/src/app` is the whole interface: `frame`, one folder for each screen, `lib` for its logic and `states` for connecting and no engine. It reaches the engine only through `ui/src/lib/client`, the one place that knows which transport is in use. `ui/src/modules/<id>/types.ts` is generated by `make bindings`. The approved design is `design/DESIGN.md`.

## Notices

`crates/lemnos-notices` decides which ends of runs to tell, and when to keep quiet. The Mac watches its own engine (`src-tauri/src/desktop/notify.rs`); a paired phone keeps listening behind a foreground service (`src-tauri/src/phone/notices.rs`, `NoticeService.kt`), with no push service. Whether a device tells is its own choice, off at first; what is told and the quiet hours are shared settings. The interface reaches this through `Transport.notices`, which a browser has not.

## Android and the local network

The app targets SDK 36 and reaches the Mac without asking. The manifest removes `ACCESS_LOCAL_NETWORK`. Raising `targetSdk` to 37 means declaring it, asking for it before pairing, and designing the refusal.

## Settings

One versioned TOML file in the data folder, written to a temporary file and renamed. One that cannot be read is moved aside and defaults are used. Unknown keys are kept.
