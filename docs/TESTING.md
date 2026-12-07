# Testing

## Automated (runs in CI)

```bash
cargo test --workspace
```

| Area | Where | Since |
|---|---|---|
| Aggregator: auto-repeat, held state, motion summing, clamping, reset | `crates/input-core/src/aggregate.rs` | M1 |
| Simulator script balance (no stuck keys), stop on hang-up | `crates/input-core/src/simulate.rs` | M1 |
| Pipeline: immediate keys, batched motion, pause drops input | `crates/app/src/pipeline.rs` | M1 |
| Request guard: Host/Origin, DNS rebinding, remote mode | `crates/overlay-server/src/guard.rs` | M1 |
| **WebSocket protocol end to end** using `--simulate` (hello, key, motion, pause, foreign Origin refused, pages served, single-instance detection) | `crates/app/tests/protocol.rs` | M1 |
| Protocol JSON shape | `crates/shared/src/protocol.rs` | M1 |
| Scancode → key id table (letters, E0 twins, F1–F24, ISO/JIS keys, VKey fallback) | `crates/input-core/src/keymap.rs` | M2 |
| Raw Input keyboard quirks: Pause E1 sequence, Ctrl+Break, NumLock, fake shifts, NumLock-off numpad, PrintScreen/SysRq, overrun | `crates/input-core/src/keyboard.rs` | M2 |
| Mouse packets: all 5 buttons, signed wheel/h-wheel, absolute devices (diff, scale, jump reset) | `crates/input-core/src/mouse.rs` | M2 |
| Device paths (USB, Bluetooth, RDP, PS/2), layout heuristic + fallback, ISO languages, learner, device filter | `crates/input-core/src/device.rs` | M2 |
| `ReleaseAll` (session lock / unplug) | `crates/input-core/src/aggregate.rs` | M2 |
| `/api/devices` in simulate mode | `crates/app/tests/protocol.rs` | M2 |
| Sector math (16/32, wraparound, normalization, decay) | `web` + Rust | M3 |
| Theme/layout schema validation (valid + invalid fixtures) | `shared` | M3 |
| Config load/save/corruption fallback | `app` | M4 |

Web pages: `cd web && npm ci && npm run typecheck`.

## Developing without Windows

```bash
cargo run -p inputviz -- --simulate
```

Open `http://127.0.0.1:7878/overlay` and `/settings`. The simulator loops a
~10 s script: held W, A/D strafe, space, shift+C, reload, bursts of left
click with recoil, right click + flick, wheel up/down/right, X1, X2, middle,
number keys, Tab, ControlRight, NumpadEnter, Escape.

## Trying real input on Windows

```bash
set INPUTVIZ_LOG=debug
cargo run -p inputviz
```

Open `http://127.0.0.1:7878/settings`: "Keyboard & mouse" shows the
detected devices, which one is active, and the suggested layout. "Live
input" shows held keys as you press them, and the preview shows mouse
motion. The log prints how many keyboards/mice were enumerated (never which
keys were pressed).

Known limitation: a key held down while a UAC prompt or Ctrl+Alt+Del screen
appears may stay lit until pressed again (Windows doesn't deliver its key-up
and doesn't announce the secure desktop). Win+L is handled.

## Manual checklist (needs real hardware/OBS)

Copy the relevant parts into your PR description and tick them.

### OBS Browser Source
- [ ] URL `http://127.0.0.1:7878/overlay` shows the overlay with a transparent background
- [ ] Two sources with different `?` parameters show different configs
- [ ] Stop inputviz → source goes blank (no error box); start it → reconnects within ~5 s
- [ ] "Shutdown source when not visible" off: switching scenes keeps it working
- [ ] Settings changes update the OBS source live (M4)

### Input (M2+)
- [ ] All letters, digits, F1–F24, arrows, nav cluster, numpad light the right keys
- [ ] Holding a key shows one press (no flicker from auto-repeat)
- [ ] **NumLock ON**: arrows/Insert/Delete/Home/End/PgUp/PgDn don't flash Shift
- [ ] **NumLock OFF**: same keys, and numpad keys work as arrows/nav
- [ ] Pause/Break, PrintScreen, NumLock, Right Alt (AltGr), Right Ctrl, NumpadEnter
- [ ] Non-US system language (e.g. German QWERTZ): keys still match physical positions
- [ ] Mouse: left/right/middle/X1/X2, wheel up/down, tilt-wheel left/right
- [ ] Mouse movement direction matches in a game that locks the cursor
- [ ] Win+L while holding W, then unlock: W is not stuck
- [ ] Remote Desktop into the PC: RDP input is ignored by default
- [ ] Pen tablet / touchscreen (absolute device): motion shows, no huge spikes
- [ ] High-polling mouse (1000 Hz+): smooth, no jitter, low CPU

### Devices (M2/M4)
- [ ] Unplug/replug keyboard while running: input continues, settings shows the change
- [ ] Two keyboards: "Active keyboard" follows the one being used
- [ ] Saved layout per keyboard is used on next launch; Re-detect works

### Game & anti-cheat
- [ ] Borderless-windowed game: overlay works while the game has focus
- [ ] Game protected by EAC (e.g. THE FINALS): launches and plays normally with inputviz running

### Privacy
- [ ] `Ctrl+Alt+P` clears the overlay instantly; typing while paused shows nothing; tray shows paused
- [ ] Visiting a random website doesn't receive input (DevTools: WS to 127.0.0.1 is refused with 403)

### Native overlay (M5)
- [ ] Always on top over a borderless game, never steals focus
- [ ] Click-through on: clicks reach the game; off + unlocked: can drag
- [ ] Multi-monitor: appears on the chosen monitor; correct at 100%/150% DPI

### Single instance
- [ ] Launching a second time opens the settings page and doesn't start a second server
