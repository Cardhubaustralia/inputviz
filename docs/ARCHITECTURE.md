# Architecture

```
            ┌──────────────── inputviz.exe ─────────────────────────────────┐
            │                                                               │
 Raw Input  │  input-core            app::pipeline         overlay-server   │   OBS Browser Source
 (WM_INPUT) │ ┌───────────┐ mpsc  ┌──────────────┐ bcast ┌──────────────┐   │  ┌──────────────────┐
 ───────────┼▶│ capture / │──────▶│ Aggregator   │──────▶│ axum         │◀──┼─▶│ /overlay (WS)    │
 --simulate │ │ simulator │ Input │ keys: now    │Server │ /ws /overlay │   │  └──────────────────┘
            │ └───────────┘ Event │ motion:120Hz │Message│ /settings    │   │  ┌──────────────────┐
            │                     │ pause: drop  │       │ /api/...     │◀──┼─▶│ /settings        │
            │                     └──────▲───────┘       └──────────────┘   │  └──────────────────┘
            │                            │ watch<bool> (privacy pause)      │
            │                  tray / hotkeys / settings API (M4)           │
            └───────────────────────────────────────────────────────────────┘
```

## Crates

| Crate | Role | Platform code |
|---|---|---|
| `shared` | Plain serde types: `InputEvent`, `ServerMessage` (the WS protocol); later config, theme and layout schemas. | none |
| `input-core` | Input sources (Raw Input on Windows, a simulator everywhere), scancode → key id table, `Aggregator`. The **only** crate allowed `unsafe`, confined to its Win32 FFI module. | `cfg(windows)` |
| `overlay-server` | axum server: embedded static files (`rust-embed`), WebSocket fan-out, REST API, request guard. Knows nothing about input capture. | none |
| `app` (bin `inputviz`) | CLI, wiring, single instance, tray, hotkeys, config. `lib.rs` exposes `start()` so integration tests can run the whole pipeline in-process. | `cfg(windows)` for tray/hotkeys |

## Threads and tasks

- **Raw Input thread** (Windows, M2): a dedicated OS thread owns a hidden
  message-only window and pumps messages. `WM_INPUT` is decoded into
  `InputEvent`s and sent on an unbounded `tokio::sync::mpsc` channel
  (`send` is non-blocking, so the message pump never waits on async code).
- **Pipeline task**: owns the `Aggregator`. Key and button changes are
  broadcast immediately; auto-repeat is dropped by tracking held state.
  Motion and wheel are summed and flushed every 8.33 ms (~120 Hz), only when
  non-zero. The privacy pause (a `watch<bool>`) drops events, resets held
  state and announces `paused` to clients.
- **Server**: one task per WebSocket client, fed from a
  `tokio::sync::broadcast` channel (capacity 1024). A slow client that lags
  skips ahead instead of blocking anyone.

## WebSocket protocol (v1)

Server → client JSON text frames, each with a `type`:

| type | fields | when |
|---|---|---|
| `hello` | `app`, `version`, `protocol`, `paused` | first frame on every connection |
| `key` | `key` (e.g. `"KeyW"`), `down` | immediately on change |
| `button` | `button` (`left`/`right`/`middle`/`x1`/`x2`), `down` | immediately on change |
| `motion` | `dx`, `dy` (device counts), `wheelX`, `wheelY` (120 per notch, +Y away from user) | per ~120 Hz frame with movement |
| `paused` | `paused` | privacy pause toggled; clients must clear all state |

Clients send nothing yet. Settings-changed notifications are added in M4.
Bump `PROTOCOL_VERSION` in `shared` and in `web/common/connection.js` on any
breaking change.

## Web pages

`web/` is plain ES modules with JSDoc types, type-checked by `tsc --checkJs`
(`web/jsconfig.json`). There's no bundler, so the files on disk are exactly
what gets served. Release builds embed `web/` and `assets/` into the
`.exe`; debug builds read them from disk on every request.

## Request guard

All HTTP and WebSocket requests must carry a `Host` of
`127.0.0.1|localhost|[::1]:<port>`, and any `Origin` must equal
`http://<Host>`. This blocks other websites in the user's browser and DNS
rebinding attacks from reading the input stream. See
`crates/overlay-server/src/guard.rs`.
