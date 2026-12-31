# Companion link

What the engine and a companion agree on (`crates/lemnos-link`). Reasons are in ADR 0006; words are in `GLOSSARY.md`. Only the companion connects.

## Ports

| | App (Android) | Browser | Tailscale HTTPS |
|---|---|---|---|
| Real | 47511 | 47512 | 47513 |
| Sandbox | 47521 | 47522 | 47523 |

If the app port is taken, a free one is used and said in the pairing code and `/hello`.

## Transport

HTTP/1.1. For Android, TLS 1.3 between two self-signed Ed25519 keys learned at pairing; each side checks only the key. An unknown key is let in only while an Android code is showing, and only to `/hello` and `/pair`. Limits are in `net/wire.rs` (1 MB in, 16 MB out, 16 KB head).

- `GET /hello`: `{ product: "lemnos", protocol: 1, sandbox, version, contract, name, boot, addresses }`. The shape never changes; `boot` is new at each launch.
- `POST /call` `{ request?, method, params }`: the result, or an error. 401 for a removed device. 202 while the change with this request number is still running; the companion asks again.
- `GET /changes`: an event stream of `changed` and `removed`, with a comment every 10 s. The companion gives up after 25 s of silence.

The engine names what it holds as `<boot>.<count>`: in the header `lemnos-state` of `/call` and `/changes`, and in each `changed` event, which may also list the modules that alone changed. Without the list anything may have changed. `lemnos-contract` on a `/call` answer names the contract it was made under.

The companion tries every known address at once and keeps the first that shows the pinned key, retries with backoff while in the foreground, and takes the address list from `/hello` on each connect. Addresses given out: private IPv4, Tailscale's and `<name>.local`, never VM, container or other VPN interfaces.

A change carries a random request number. When the answer is lost the same number is sent again, and `unconfirmed` is returned only after 30 s without reaching the engine.

An act of a module may bring its own number, as `request` beside its parameters; the companion (or the browser's transport) sends it under that one. The interface does so for `send`, `carryOn` and `giveTo`, keeps number and words on the device until the engine has answered, also over a restart, and asks again under the same number on reconnecting. The engine runs a number once and answers with what it answered then, for seven days; the interface stops asking after six.

## Pairing

The QR for Android holds `lemnos://pair?v=1&s=<0|1 sandbox>&k=<key>&p=<port>&a=<addresses>&t=<secret>`; for a browser, `https://<name>:<port>/pair#<secret>`. An 8-digit code can be typed instead.

SPAKE2 with the secret or the digits as password, then an HMAC each way over the transcript, which includes both TLS keys. Names are swapped and both sides store the other. A code lasts 120 s and three wrong tries end it. Sandbox and real refuse each other.

A browser posts the secret or code to `/pair` over the Tailscale address and gets a token in a `Secure; HttpOnly; SameSite=Strict` cookie, renewed on use; only its hash is stored. The Mac keeps `devices.json` and its key, owner-only, in the `link` folder of its data.

## Removal

A companion erases what it keeps when the engine answers 401, not on the `removed` event alone.

## Browsers

The browser listener binds 127.0.0.1 and runs only while browser access is on. Requests must name the Tailscale host; `/call` and `/changes` need the cookie; responses carry a strict content security policy. Tailscale is run through its command-line tool, never a shell; only Lemnos's own HTTPS port is added or removed, and never Funnel.

## Saved copy

A companion keeps the latest answers to reads (`engine_info`, `modules_list`, `settings_get`, `home`, `module_query`), one AES-256-GCM file each, with the key in the Android Keystore. A copy is marked current while the open change stream says the engine still holds what it held then. A copy that is not marked current is still shown, at a cold start too, under the time it was read. That time moves on with every word the change stream says (`heardAt` of the device): until then what had been read was still so. It is read only, and erased on removal and unpairing. A browser keeps none: it stores its theme, text size and motion, that it is paired, and, in the tab alone, a send not yet confirmed. What it shows while away it calls last read.

## Device methods

`devices_list`, `device_pair_start { kind }`, `device_pair_cancel`, `device_remove { id }`, `browser_access_set { enabled }`. Their types are in `ui/src/lib/client/bindings.ts`. Core answers them with `prerequisite`; a host with a link answers them itself.
