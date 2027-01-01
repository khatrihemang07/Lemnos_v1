# Building and testing

One Mac with 8 GB, often shared by several sessions. These rules come from measurements made on the code Lemnos starts from.

## Commands

`make help` lists them. `make verify` runs every check and is run before merging. `make serve` starts the dev server with invented data; with `ARGS=--browser`, after `pnpm -C ui build:sandbox`, browser access can be turned on in its Settings and is served over Tailscale on the Sandbox's port (turn it off again before quitting). `make build` and `make android` build the signed apps (see `docs/releasing.md` for the one-time setup).

## One heavy step at a time

`scripts/with-env.sh` takes one lock for the whole Mac, `~/Library/Caches/heavy-step.lock`, before cargo builds, checks and tests, Gradle and the interface tests. What stays open (`make serve`, `make dev`) and short steps do not wait. It says who holds the lock and frees it however that ends.

## Worktrees

A new worktree made with Worktrunk (`.config/wt.toml`) copies the main folder's `target/`, and `scripts/keep-dates.sh` keeps file dates so cargo does not compile every crate again.

## Rules

- `version` in `Cargo.toml` stays `0.0.0`. The app's version is in `src-tauri/tauri.conf.json` and `ui/package.json`.
- Do not run the two test suites side by side, or share one `target/` between worktrees.
- A test that failed under load is not yet broken code: `make verify` runs it again alone and names it.
- Old builds of our own crates are never deleted by cargo. `make trim` shows what can go; `make trim YES=1` deletes it.

## Sharing out the work

- Light work (reading, editing, reviews, device checks) runs side by side, also beside a build. Two heavy steps at once are slower than one after the other, and make sound tests fail.
- Agents that build side by side each have a worktree, so that none builds another's half-written code.
- No rule names a model: which one is used changes with the usage that is left.
- A branch named like a version clashes with the release's tag: git then takes one for the other.
- Merged worktrees are removed at once. Eighteen had gathered by 1 January 2027; without them and old builds 4 GB more was free.
