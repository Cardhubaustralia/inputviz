//! Decoding `RAWKEYBOARD` packets into key events.
//!
//! This is platform-independent so the quirk handling can be unit-tested on
//! any OS. The Win32 layer copies the four relevant fields into [`RawKey`].
//!
//! Raw Input quirks handled here:
//!
//! * **E0 prefix** (`RI_KEY_E0`): distinguishes right Ctrl/Alt, the nav
//!   cluster, arrows, NumpadEnter, NumpadDivide etc. from their twins.
//! * **Pause/Break** arrives as `E1 1D` (VKey `VK_PAUSE`) followed by a
//!   second packet `45` that must be swallowed, or it would look like
//!   NumLock. Ctrl+Pause arrives as `E0 46` instead.
//! * **NumLock** arrives as plain `45` (no E0) despite being an extended key.
//! * **Fake shifts**: with NumLock on, pressing Insert/Delete/Home/End/
//!   PageUp/PageDown/arrows makes the keyboard send `E0 2A`/`E0 36` (a fake
//!   Shift release/press around the key). These are dropped.
//! * **PrintScreen** is `E0 37`; with Alt held it becomes SysRq `54`. Both
//!   map to `PrintScreen`. Some keyboards only send the key-up.
//! * **Overrun** packets (`0xFF`) and **VKey 0xFF** ("part of an escape
//!   sequence") are dropped.
//! * Scancode 0 with a valid VKey (some virtual keyboards) falls back to a
//!   VKey table.

use shared::InputEvent;

use crate::keymap;

/// `RI_KEY_BREAK`: key released.
pub const RI_KEY_BREAK: u16 = 0x01;
/// `RI_KEY_E0`: scancode had the E0 prefix.
pub const RI_KEY_E0: u16 = 0x02;
/// `RI_KEY_E1`: scancode had the E1 prefix (only Pause uses it).
pub const RI_KEY_E1: u16 = 0x04;

const VK_PAUSE: u16 = 0x13;
const VK_NUMLOCK: u16 = 0x90;
const VK_FAKE: u16 = 0xFF;
const KEYBOARD_OVERRUN_MAKE_CODE: u16 = 0xFF;

/// The fields of `RAWKEYBOARD` that matter for decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawKey {
    pub make_code: u16,
    pub flags: u16,
    pub vkey: u16,
}

/// Stateful decoder (one per process is fine; the only state is the Pause
/// sequence, which a single keyboard sends back to back).
#[derive(Debug, Default)]
pub struct KeyboardDecoder {
    swallow_next_45: bool,
}

impl KeyboardDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode one packet. `None` means "ignore this packet".
    pub fn decode(&mut self, raw: RawKey) -> Option<InputEvent> {
        let up = raw.flags & RI_KEY_BREAK != 0;
        let e0 = raw.flags & RI_KEY_E0 != 0;
        let e1 = raw.flags & RI_KEY_E1 != 0;

        // Second half of the Pause sequence.
        if self.swallow_next_45 {
            self.swallow_next_45 = false;
            if raw.make_code == 0x45 && !e0 && !e1 {
                return None;
            }
        }

        if raw.make_code == KEYBOARD_OVERRUN_MAKE_CODE {
            return None;
        }

        let key = if e1 {
            // Only Pause uses E1 (E1 1D 45). Anything else is unknown.
            if raw.make_code == 0x1D || raw.vkey == VK_PAUSE {
                self.swallow_next_45 = true;
                "Pause"
            } else {
                return None;
            }
        } else if raw.vkey == VK_FAKE {
            return None;
        } else if e0 && (raw.make_code == 0x2A || raw.make_code == 0x36) {
            // Fake shift around nav keys when NumLock is on.
            return None;
        } else if raw.vkey == VK_NUMLOCK {
            "NumLock"
        } else if raw.make_code == 0 {
            keymap::key_id_from_vkey(raw.vkey)?
        } else {
            keymap::key_id(raw.make_code, e0)?
        };

        Some(if up {
            InputEvent::KeyUp { key: key.into() }
        } else {
            InputEvent::KeyDown { key: key.into() }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(make_code: u16, flags: u16, vkey: u16) -> RawKey {
        RawKey {
            make_code,
            flags,
            vkey,
        }
    }
    fn down(k: &str) -> Option<InputEvent> {
        Some(InputEvent::KeyDown { key: k.into() })
    }
    fn up(k: &str) -> Option<InputEvent> {
        Some(InputEvent::KeyUp { key: k.into() })
    }

    #[test]
    fn plain_key_down_and_up() {
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0x11, 0, 0x57)), down("KeyW"));
        assert_eq!(d.decode(raw(0x11, RI_KEY_BREAK, 0x57)), up("KeyW"));
    }

    #[test]
    fn extended_keys() {
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0x1D, RI_KEY_E0, 0x11)), down("ControlRight"));
        assert_eq!(d.decode(raw(0x1C, RI_KEY_E0, 0x0D)), down("NumpadEnter"));
        assert_eq!(
            d.decode(raw(0x48, RI_KEY_E0 | RI_KEY_BREAK, 0x26)),
            up("ArrowUp")
        );
    }

    #[test]
    fn pause_sequence_is_one_key_not_numlock() {
        let mut d = KeyboardDecoder::new();
        // Press: E1 1D (VK_PAUSE), then 45 (VK 0xFF on most drivers).
        assert_eq!(d.decode(raw(0x1D, RI_KEY_E1, VK_PAUSE)), down("Pause"));
        assert_eq!(d.decode(raw(0x45, 0, VK_FAKE)), None);
        // Some drivers report the second half with a real-looking VKey;
        // it must still not become NumLock.
        assert_eq!(
            d.decode(raw(0x1D, RI_KEY_E1 | RI_KEY_BREAK, VK_PAUSE)),
            up("Pause")
        );
        assert_eq!(d.decode(raw(0x45, RI_KEY_BREAK, VK_NUMLOCK)), None);
        // And the swallow flag doesn't leak into the next real key.
        assert_eq!(d.decode(raw(0x45, 0, VK_NUMLOCK)), down("NumLock"));
    }

    #[test]
    fn ctrl_break_is_pause() {
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0x46, RI_KEY_E0, 0x03)), down("Pause"));
    }

    #[test]
    fn numlock_with_and_without_e0() {
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0x45, 0, VK_NUMLOCK)), down("NumLock"));
        assert_eq!(d.decode(raw(0x45, RI_KEY_E0, VK_NUMLOCK)), down("NumLock"));
    }

    #[test]
    fn fake_shifts_are_dropped_real_shifts_are_kept() {
        let mut d = KeyboardDecoder::new();
        // NumLock on, press Insert: E0 2A (fake), E0 52 (Insert).
        assert_eq!(d.decode(raw(0x2A, RI_KEY_E0, 0x10)), None);
        assert_eq!(d.decode(raw(0x52, RI_KEY_E0, 0x2D)), down("Insert"));
        assert_eq!(
            d.decode(raw(0x52, RI_KEY_E0 | RI_KEY_BREAK, 0x2D)),
            up("Insert")
        );
        assert_eq!(d.decode(raw(0x2A, RI_KEY_E0 | RI_KEY_BREAK, 0x10)), None);
        // Right-shift fake (E0 36) too.
        assert_eq!(d.decode(raw(0x36, RI_KEY_E0, 0x10)), None);
        // Real shifts have no E0.
        assert_eq!(d.decode(raw(0x2A, 0, 0x10)), down("ShiftLeft"));
        assert_eq!(d.decode(raw(0x36, 0, 0x10)), down("ShiftRight"));
    }

    #[test]
    fn numlock_off_numpad_keys_stay_numpad() {
        // With NumLock off, Numpad8 sends VK_UP but scancode 48 *without* E0.
        // The physical key is still Numpad8.
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0x48, 0, 0x26)), down("Numpad8"));
        assert_eq!(d.decode(raw(0x52, 0, 0x2D)), down("Numpad0"));
    }

    #[test]
    fn print_screen_variants() {
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0x37, RI_KEY_E0, 0x2C)), down("PrintScreen"));
        assert_eq!(
            d.decode(raw(0x37, RI_KEY_E0 | RI_KEY_BREAK, 0x2C)),
            up("PrintScreen")
        );
        // Alt+PrintScreen = SysRq.
        assert_eq!(d.decode(raw(0x54, 0, 0x2C)), down("PrintScreen"));
    }

    #[test]
    fn junk_is_ignored() {
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0xFF, 0, 0xFF)), None, "overrun");
        assert_eq!(d.decode(raw(0x2A, 0, VK_FAKE)), None, "fake vkey");
        assert_eq!(d.decode(raw(0x55, 0, 0)), None, "unknown scancode");
        assert_eq!(d.decode(raw(0x20, RI_KEY_E1, 0)), None, "unknown E1");
    }

    #[test]
    fn zero_scancode_falls_back_to_vkey() {
        let mut d = KeyboardDecoder::new();
        assert_eq!(d.decode(raw(0, 0, 0x41)), down("KeyA"));
        assert_eq!(
            d.decode(raw(0, 0, 0xE7)),
            None,
            "VK_PACKET (unicode injection)"
        );
    }
}
