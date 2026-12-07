# Decisions log

Small decisions made during development, so neither maintainer has to guess
why something is the way it is. Newest last. Change a decision by adding a
new entry, not by editing an old one.

| # | Date | Decision | Why |
|---|---|---|---|
| 1 | 2026-12-06 | **Web pages are plain ES modules + JSDoc types, checked with `tsc --checkJs`. No bundler, no framework.** | Files on disk are exactly what's served, so the `.exe` build doesn't depend on Node, debug builds hot-reload from disk, and CI still type-checks. We can switch to `.ts` + esbuild later if the pages outgrow this. |
| 2 | 2026-12-06 | **Key ids follow the web `KeyboardEvent.code` naming** (`KeyW`, `ShiftLeft`, `NumpadEnter`, `IntlBackslash`, …). | A well-documented standard, independent of keyboard language, and familiar to anyone writing layouts. |
| 3 | 2026-12-06 | **The server rejects requests whose `Host` isn't loopback or whose `Origin` doesn't match.** | Binding to 127.0.0.1 doesn't stop other websites in the user's browser (or DNS rebinding) from opening a WebSocket and reading keystrokes. |
| 4 | 2026-12-06 | **Single instance via the port**: if the port is busy and `/api/health` answers as inputviz, open the settings page and exit. A named Win32 mutex is added in M4. | Works cross-platform now (testable in CI) and covers the common case. |
| 5 | 2026-12-06 | **Auto-repeat is filtered in the aggregator** (by held state), in addition to the Raw Input layer. | One place guarantees it for every input source, including the simulator. |
| 6 | 2026-12-06 | **Motion frames are only sent when something moved**; the pipeline ticks at 8.333 ms (~120 Hz) and skips missed ticks. | No idle traffic; no burst of catch-up frames after a stall. |
| 7 | 2026-12-06 | **During a privacy pause, events are dropped, not queued**, and the aggregator resets. | Nothing typed during a pause may ever reach a page. |
| 8 | 2026-12-06 | **The axum stack is axum 0.8, tokio 1, rust-embed 8** (with `include-exclude` and `interpolate-folder-path`). | Current stable versions. rust-embed gives a single-file release with disk reads in debug. |
| 9 | 2026-12-06 | **`input-core` uses `unsafe_code = "deny"` (not forbid)** so its Win32 FFI module can `#![allow(unsafe_code)]`. All other crates `forbid`. | Rust can't relax `forbid` per-module. |
| 10 | 2026-12-06 | **Copyright holder: "Cardhubaustralia"**, taken from the existing LICENSE. | Was already set when the repository was created. |
| 11 | 2026-12-06 | **Minimum Rust version 1.80.** | Recent enough for current axum/tokio. Can bump if a dependency needs it. |
| 12 | 2026-12-06 | **Windows release builds use `windows_subsystem = "windows"`** (no console window). Debug builds keep the console for logs. | It's a tray app. |
