# The engine knows nothing about Tauri

The engine (modules, settings, Activity, the AI record and the API) lives in `crates/lemnos-core`, which has no Tauri dependency. The Mac app is a thin host around it: window, menus and one command that forwards calls. Companions must reach the same calls over a transport other than Tauri's, and the dev server already does, which keeps the separation honest.

## Considered options

- **Tauri commands as the API**: less code, but every call would need a second implementation behind the companions' transport.
- **A separate background service**: rejected for now. It is harder to install, update and debug, and nothing needs the engine once the app has quit.
