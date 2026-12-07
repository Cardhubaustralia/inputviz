# Safety: what inputviz does and doesn't do

This document is for streamers who play games protected by anti-cheat
software (Easy Anti-Cheat, BattlEye, Vanguard, …) and for reviewers checking
our claims. If any code contradicts this file, that is a bug: please report
it (see [SECURITY.md](../SECURITY.md)).

## The design in one paragraph

inputviz is an ordinary desktop app. It asks Windows to deliver keyboard and
mouse input to **its own** hidden window, using the same documented API that
games, drawing apps and accessibility tools use. It then serves a web page on
your own computer, which OBS displays as a Browser Source. The game is never
touched: nothing is loaded into it, drawn into it, or read from it.

## Windows APIs we use

| API | Why |
|---|---|
| `RegisterRawInputDevices` with `RIDEV_INPUTSINK` (and `RIDEV_DEVNOTIFY`) | Receive keyboard/mouse input while another window (the game) has focus, plus device plug/unplug notifications. Registered on our own message-only window. |
| `GetRawInputData` | Read each `WM_INPUT` packet (scancode, flags, mouse deltas, buttons, wheel). |
| `GetRawInputDeviceList`, `GetRawInputDeviceInfoW` | List keyboards/mice and read their device path and key counts, for layout auto-detect. |
| `CreateFileW` on a keyboard/mouse's **own HID device path, with zero access rights**, then `HidD_GetProductString` and `CloseHandle` | Read the device's friendly name (e.g. "G915 TKL"). Zero access rights only allow attribute queries; nothing is read from or written to the device. |
| `WTSRegisterSessionNotification` | Learn when Windows locks (Win+L), so keys held at that moment are released on the overlay; their key-ups never arrive. |
| `GetSystemMetrics` | Screen size, to scale absolute-position devices (pen tablets, remote desktop). |
| `CreateWindowExW(…, HWND_MESSAGE, …)`, `GetMessageW`, `DispatchMessageW` | The hidden message-only window that receives `WM_INPUT`. It's never shown and receives no broadcasts. |
| `GetKeyboardType`, `GetKeyboardLayout` | Guess ANSI vs ISO layout. Reads system settings only. |
| `RegisterHotKey` | Global hotkeys (privacy pause, toggle overlay). |
| `GetForegroundWindow`, `GetWindowTextW` | **Only if you enable it** (off by default): read the foreground window's *title* to show input only while it matches your list. Nothing else about that window or its process is read. |
| `Shell_NotifyIcon` (via the `tray-icon` crate) | Tray icon. |
| HKCU `...\CurrentVersion\Run` registry value | **Only if you enable** "Start with Windows". |
| Optional native overlay (Milestone 5): a normal top-level window of our own, with `WS_EX_LAYERED \| WS_EX_TRANSPARENT \| WS_EX_TOPMOST \| WS_EX_NOACTIVATE` | Shows the overlay on your monitor over borderless-windowed games. It's a separate window composited by Windows (DWM), not drawn inside the game. |

## Techniques we never use

- `SetWindowsHookEx` (`WH_KEYBOARD_LL`, `WH_MOUSE_LL` or any other hook)
- DLL injection, `CreateRemoteThread`, `WriteProcessMemory`
- `OpenProcess`, `ReadProcessMemory`, process or module enumeration
- Hooking DirectX, OpenGL or Vulkan, or any overlay that renders inside the
  game's swap chain
- Kernel drivers, or any input *injection* (`SendInput`)
- Exclusive-fullscreen overlays (not supported; see Milestone 5 notes)

CI and code review check for these. The Win32 FFI is confined to one
small module in `crates/input-core` (the only place `unsafe` is allowed),
which keeps the API surface easy to review.

## Honest disclaimer

**No overlay can guarantee it is safe with every anti-cheat.** Anti-cheat
rules aren't public and change over time. inputviz avoids every technique
anti-cheats are known to flag, and Raw Input with `RIDEV_INPUTSINK` is widely
used by legitimate software. But we can't promise any particular game won't
object. If in doubt, check with the game's support. You use inputviz at your
own risk; see the MIT license.

## Privacy

inputviz sees everything you type, everywhere. Protections:

1. **Local only.** The server binds to `127.0.0.1`. Binding to any other
   address requires `--allow-remote` (or the matching config flag) and logs a
   warning.
2. **Other websites can't listen in.** A website open in your browser could
   try to connect to `ws://127.0.0.1:7878`. The server rejects any request
   whose `Origin` isn't the inputviz page itself, and any request whose
   `Host` isn't a loopback address (which blocks DNS rebinding).
3. **Privacy pause** (`Ctrl+Alt+P` by default): input is dropped at the
   pipeline, held keys are forgotten, and every overlay clears immediately.
   Events that happen during a pause are never queued or sent later.
4. **Foreground-title filter** (optional, off by default): show input only
   while the focused window's title matches your list (e.g. "THE FINALS").
5. **No keystroke logging.** Nothing about keys or text is written to disk.
   Logs contain counts and states only. Contributors must keep it that way
   (see CONTRIBUTING).
6. **No network.** No telemetry, analytics or update checks.

Anyone who can run programs on your PC as you could read the local stream,
but such a program could also read your keyboard directly, so this adds no
new exposure.
