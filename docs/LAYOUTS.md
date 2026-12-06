# Keyboard layouts

> Layout rendering lands in **Milestone 3**. This page will document the full
> schema then. Planned shape, for orientation:

Layouts are JSON files in `assets/layouts/` (built in) or
`%APPDATA%\inputviz\layouts\` (yours). Each key has:

- `id`: the physical key id (web `KeyboardEvent.code` style: `KeyW`,
  `ShiftLeft`, `NumpadEnter`, `IntlBackslash`, …)
- `label` (and optional secondary label)
- `x`, `y`, `w`, `h` in **key units** (1u = one standard key), so scaling is
  trivial
- optional `shape` for non-rectangular keys (ISO Enter, tall numpad keys)

Built-in layouts: `full-104-ansi` (default), `full-105-iso`, `tkl`, `75`,
`60`, `wasd-compact`.
