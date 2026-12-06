# inputviz

A keyboard and mouse input overlay for streamers, built in Rust for Windows.
inputviz reads your input with the **Windows Raw Input API**, serves an overlay
page on your own computer, and you add that page to **OBS as a Browser
Source**. Nothing is drawn into, injected into or attached to your game.

> **Status:** early development (Milestone 2 of 5). Raw Input capture,
> device detection, the server and `--simulate` mode work; the full
> keyboard/mouse renderer, themes and the settings UI are in progress. See
> [Roadmap](#roadmap).

<!-- Screenshots go here once the renderer lands (Milestone 3). -->

## Safety & Privacy

**Short version:** inputviz uses only the standard, documented Windows API
that any app can use to receive keyboard and mouse input. It does not hook,
inject, or read other programs. Your input never leaves your PC unless you
explicitly turn on remote access.

What inputviz **does**:

- Registers for keyboard and mouse input with `RegisterRawInputDevices`
  (`RIDEV_INPUTSINK`) on a hidden window **owned by inputviz itself**, and
  reads it with `GetRawInputData`.
- Uses `RegisterHotKey` for global hotkeys.
- Optionally reads the **title** of the foreground window
  (`GetForegroundWindow` + `GetWindowTextW`) if you enable "only show input
  while a matching window is focused". Off by default.
- Serves the overlay on `127.0.0.1` (this computer only), and rejects
  requests from other websites open in your browser.

What inputviz **does not do**:

- No `SetWindowsHookEx` / low-level keyboard or mouse hooks.
- No DLL injection, no opening other processes, no reading other processes'
  memory, no process enumeration.
- No DirectX / OpenGL / Vulkan hooks, no drawing inside the game.
- No logging of keystrokes to disk, ever. Debug logs never contain key names
  or typed text.
- No network access beyond the local server (no telemetry, no update checks).

**Anti-cheat:** the users of this project stream games protected by Easy
Anti-Cheat and similar systems. inputviz is designed to avoid every technique
those systems are known to look for (see above). **Still, no third-party
overlay can guarantee how an anti-cheat will behave**: anti-cheat rules are
private and change without notice. Use at your own risk, and check your
game's rules.

**Privacy:** inputviz sees every key you press, including passwords typed in
other apps. To keep that safe:

- The server listens on `127.0.0.1` only. Listening on your network needs an
  explicit `--allow-remote` flag and prints a warning.
- Press **`Ctrl+Alt+P`** (configurable) to pause instantly: broadcasting stops
  and the overlay clears. *(Hotkey arrives in Milestone 4; the pause itself
  already works in the pipeline.)*

Full details: [docs/SAFETY.md](docs/SAFETY.md).

## Quick start

1. Download `inputviz.exe` from the
   [latest release](https://github.com/Cardhubaustralia/inputviz/releases)
   and run it. It's a single file; no installer.
2. In OBS: **Sources → + → Browser**, then set:
   - **URL:** `http://127.0.0.1:7878/overlay`
   - **Width / Height:** `1200 × 400` for keyboard + mouse; `900 × 320` for
     keyboard only; `300 × 300` for `?only=mouse`. Scale the source in OBS or
     with `?scale=`.
   - **Shutdown source when not visible:** off (keeps the connection alive).
   - **Refresh browser when scene becomes active:** optional.
   - Leave "Custom CSS" as it is; the page background is already transparent.
3. Open **http://127.0.0.1:7878/settings** (or use the tray icon, once it's in)
   to pick a theme and layout.

## Build from source

Requirements: Rust stable (1.80+). Node.js 20+ only if you work on the web
pages (for type-checking).

```bash
git clone https://github.com/Cardhubaustralia/inputviz.git
cd inputviz
cargo run -p inputviz -- --simulate
```

`--simulate` generates fake input, so it works on Windows, macOS and Linux.
Then open `http://127.0.0.1:7878/overlay`. Without `--simulate` (Windows only)
real input is used.

Other useful commands:

```bash
cargo test --workspace                                 # all tests
cargo clippy --workspace --all-targets -- -D warnings  # lints (CI runs this)
cargo build --release -p inputviz                      # target/release/inputviz.exe
cd web && npm ci && npm run typecheck                  # check the web pages
```

Command-line options: `inputviz --help`. Logging verbosity:
`INPUTVIZ_LOG=debug`.

In debug builds, web pages are read from `web/` on every request, so edit and
refresh. Release builds embed them in the `.exe`.

## Configuration & folders

| What | Where |
|---|---|
| Config | `%APPDATA%\inputviz\config.json` (Milestone 4) |
| Your themes | `%APPDATA%\inputviz\themes\` |
| Your keyboard layouts | `%APPDATA%\inputviz\layouts\` |

## Troubleshooting

**"port 7878 is already used by another program"**: start with
`--port 7879` (or change the port in settings) and update the OBS URL.
If inputviz itself is already running, a second launch just opens the
settings page.

**OBS shows nothing**: check the URL is exactly
`http://127.0.0.1:<port>/overlay`, that inputviz is running, and that
"Shutdown source when not visible" is off. Right-click the source →
**Interact** or **Refresh**. The overlay intentionally shows nothing while
it can't reach inputviz, and reconnects on its own.

**Keyboard not detected / wrong layout**: the settings page lists every
keyboard Windows reports, which one is active, and the suggested layout.
Many keyboards report a generic key count, so inputviz falls back to
full-size when unsure. A manual override and "Learn my keyboard" arrive in
Milestone 4. If keys from a remote-desktop or macro tool are missing, that's
the default filter for virtual devices.

**Keys stay lit after Win+L / unplugging**: shouldn't happen (held keys are
released on session lock and device removal). Please report it if it does.

**"forbidden" in the browser**: open the page via `127.0.0.1` or
`localhost`, not your PC's network name or IP (that's the anti-snooping
guard; see Safety).

## Roadmap

1. ✅ Skeleton: workspace, CI, `--simulate`, server + WebSocket
2. ✅ Raw Input keyboard/mouse capture, device enumeration
3. Overlay rendering: layouts, mouse + movement sectors, themes, URL params
4. Settings UI, config, theme import/export, tray, hotkeys, privacy pause
5. Optional on-screen native overlay window, polish, first release

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Architecture overview:
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## License

[MIT](LICENSE) © Cardhubaustralia
