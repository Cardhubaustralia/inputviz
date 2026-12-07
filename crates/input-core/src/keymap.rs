//! Scancode → key id mapping.
//!
//! Keys are identified by their **PC/AT set-1 scancode** plus the E0
//! "extended" prefix, which together name a *physical* key position. The
//! returned ids follow the W3C UI Events `KeyboardEvent.code` names (Windows
//! column of <https://www.w3.org/TR/uievents-code/>), so they don't depend on
//! the keyboard language: the key right of Tab is always `"KeyQ"`, even on an
//! AZERTY layout where it types "A".
//!
//! Special cases (Pause's E1 sequence, NumLock, fake shifts, PrintScreen)
//! are handled one level up, in [`crate::keyboard`].

/// Look up the key id for a set-1 scancode (`0x01..=0xFF`) with or without
/// the E0 prefix. Returns `None` for codes with no standard key.
pub fn key_id(scancode: u16, e0: bool) -> Option<&'static str> {
    if e0 {
        extended(scancode)
    } else {
        plain(scancode)
    }
}

fn plain(sc: u16) -> Option<&'static str> {
    Some(match sc {
        0x01 => "Escape",
        0x02 => "Digit1",
        0x03 => "Digit2",
        0x04 => "Digit3",
        0x05 => "Digit4",
        0x06 => "Digit5",
        0x07 => "Digit6",
        0x08 => "Digit7",
        0x09 => "Digit8",
        0x0A => "Digit9",
        0x0B => "Digit0",
        0x0C => "Minus",
        0x0D => "Equal",
        0x0E => "Backspace",
        0x0F => "Tab",
        0x10 => "KeyQ",
        0x11 => "KeyW",
        0x12 => "KeyE",
        0x13 => "KeyR",
        0x14 => "KeyT",
        0x15 => "KeyY",
        0x16 => "KeyU",
        0x17 => "KeyI",
        0x18 => "KeyO",
        0x19 => "KeyP",
        0x1A => "BracketLeft",
        0x1B => "BracketRight",
        0x1C => "Enter",
        0x1D => "ControlLeft",
        0x1E => "KeyA",
        0x1F => "KeyS",
        0x20 => "KeyD",
        0x21 => "KeyF",
        0x22 => "KeyG",
        0x23 => "KeyH",
        0x24 => "KeyJ",
        0x25 => "KeyK",
        0x26 => "KeyL",
        0x27 => "Semicolon",
        0x28 => "Quote",
        0x29 => "Backquote",
        0x2A => "ShiftLeft",
        0x2B => "Backslash",
        0x2C => "KeyZ",
        0x2D => "KeyX",
        0x2E => "KeyC",
        0x2F => "KeyV",
        0x30 => "KeyB",
        0x31 => "KeyN",
        0x32 => "KeyM",
        0x33 => "Comma",
        0x34 => "Period",
        0x35 => "Slash",
        0x36 => "ShiftRight",
        0x37 => "NumpadMultiply",
        0x38 => "AltLeft",
        0x39 => "Space",
        0x3A => "CapsLock",
        0x3B => "F1",
        0x3C => "F2",
        0x3D => "F3",
        0x3E => "F4",
        0x3F => "F5",
        0x40 => "F6",
        0x41 => "F7",
        0x42 => "F8",
        0x43 => "F9",
        0x44 => "F10",
        0x45 => "NumLock",
        0x46 => "ScrollLock",
        0x47 => "Numpad7",
        0x48 => "Numpad8",
        0x49 => "Numpad9",
        0x4A => "NumpadSubtract",
        0x4B => "Numpad4",
        0x4C => "Numpad5",
        0x4D => "Numpad6",
        0x4E => "NumpadAdd",
        0x4F => "Numpad1",
        0x50 => "Numpad2",
        0x51 => "Numpad3",
        0x52 => "Numpad0",
        0x53 => "NumpadDecimal",
        // Alt+PrintScreen produces SysRq (0x54) instead of E0 37.
        0x54 => "PrintScreen",
        // The extra key left of Z on ISO keyboards (and right of Shift on some).
        0x56 => "IntlBackslash",
        0x57 => "F11",
        0x58 => "F12",
        0x59 => "NumpadEqual",
        0x64 => "F13",
        0x65 => "F14",
        0x66 => "F15",
        0x67 => "F16",
        0x68 => "F17",
        0x69 => "F18",
        0x6A => "F19",
        0x6B => "F20",
        0x6C => "F21",
        0x6D => "F22",
        0x6E => "F23",
        0x70 => "KanaMode",
        0x73 => "IntlRo",
        0x76 => "F24",
        0x79 => "Convert",
        0x7B => "NonConvert",
        0x7D => "IntlYen",
        0x7E => "NumpadComma",
        0xF1 => "Lang2",
        0xF2 => "Lang1",
        _ => return None,
    })
}

fn extended(sc: u16) -> Option<&'static str> {
    Some(match sc {
        0x10 => "MediaTrackPrevious",
        0x19 => "MediaTrackNext",
        0x1C => "NumpadEnter",
        0x1D => "ControlRight",
        0x20 => "AudioVolumeMute",
        0x21 => "LaunchApp2",
        0x22 => "MediaPlayPause",
        0x24 => "MediaStop",
        0x2E => "AudioVolumeDown",
        0x30 => "AudioVolumeUp",
        0x32 => "BrowserHome",
        0x35 => "NumpadDivide",
        0x37 => "PrintScreen",
        0x38 => "AltRight",
        0x45 => "NumLock",
        // Ctrl+Pause sends "Break" as E0 46.
        0x46 => "Pause",
        0x47 => "Home",
        0x48 => "ArrowUp",
        0x49 => "PageUp",
        0x4B => "ArrowLeft",
        0x4D => "ArrowRight",
        0x4F => "End",
        0x50 => "ArrowDown",
        0x51 => "PageDown",
        0x52 => "Insert",
        0x53 => "Delete",
        0x5B => "MetaLeft",
        0x5C => "MetaRight",
        0x5D => "ContextMenu",
        0x5E => "Power",
        0x5F => "Sleep",
        0x63 => "WakeUp",
        0x65 => "BrowserSearch",
        0x66 => "BrowserFavorites",
        0x67 => "BrowserRefresh",
        0x68 => "BrowserStop",
        0x69 => "BrowserForward",
        0x6A => "BrowserBack",
        0x6B => "LaunchApp1",
        0x6C => "LaunchMail",
        0x6D => "MediaSelect",
        _ => return None,
    })
}

/// Every key id this table can produce, for layout validation.
pub fn all_key_ids() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = (0..=0xFFu16)
        .flat_map(|sc| [plain(sc), extended(sc)])
        .flatten()
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Fallback for devices that report a virtual-key code but scancode 0
/// (some virtual keyboards and remapping tools). Covers the common keys only.
pub fn key_id_from_vkey(vkey: u16) -> Option<&'static str> {
    const LETTERS: [&str; 26] = [
        "KeyA", "KeyB", "KeyC", "KeyD", "KeyE", "KeyF", "KeyG", "KeyH", "KeyI", "KeyJ", "KeyK",
        "KeyL", "KeyM", "KeyN", "KeyO", "KeyP", "KeyQ", "KeyR", "KeyS", "KeyT", "KeyU", "KeyV",
        "KeyW", "KeyX", "KeyY", "KeyZ",
    ];
    const DIGITS: [&str; 10] = [
        "Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8",
        "Digit9",
    ];
    Some(match vkey {
        0x41..=0x5A => LETTERS[usize::from(vkey - 0x41)],
        0x30..=0x39 => DIGITS[usize::from(vkey - 0x30)],
        0x70..=0x7B => [
            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
        ][usize::from(vkey - 0x70)],
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x1B => "Escape",
        0x20 => "Space",
        0x25 => "ArrowLeft",
        0x26 => "ArrowUp",
        0x27 => "ArrowRight",
        0x28 => "ArrowDown",
        0x2D => "Insert",
        0x2E => "Delete",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0xA0 => "ShiftLeft",
        0xA1 => "ShiftRight",
        0xA2 => "ControlLeft",
        0xA3 => "ControlRight",
        0xA4 => "AltLeft",
        0xA5 => "AltRight",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_follow_physical_qwerty_positions() {
        assert_eq!(key_id(0x10, false), Some("KeyQ"));
        assert_eq!(key_id(0x11, false), Some("KeyW"));
        assert_eq!(key_id(0x1E, false), Some("KeyA"));
        assert_eq!(key_id(0x1F, false), Some("KeyS"));
        assert_eq!(key_id(0x20, false), Some("KeyD"));
        assert_eq!(key_id(0x2C, false), Some("KeyZ"));
        assert_eq!(key_id(0x32, false), Some("KeyM"));
    }

    #[test]
    fn e0_distinguishes_left_right_and_numpad() {
        let pairs = [
            (0x1D, "ControlLeft", "ControlRight"),
            (0x38, "AltLeft", "AltRight"),
            (0x1C, "Enter", "NumpadEnter"),
            (0x35, "Slash", "NumpadDivide"),
            (0x47, "Numpad7", "Home"),
            (0x48, "Numpad8", "ArrowUp"),
            (0x49, "Numpad9", "PageUp"),
            (0x4B, "Numpad4", "ArrowLeft"),
            (0x4D, "Numpad6", "ArrowRight"),
            (0x4F, "Numpad1", "End"),
            (0x50, "Numpad2", "ArrowDown"),
            (0x51, "Numpad3", "PageDown"),
            (0x52, "Numpad0", "Insert"),
            (0x53, "NumpadDecimal", "Delete"),
            (0x37, "NumpadMultiply", "PrintScreen"),
            (0x46, "ScrollLock", "Pause"),
        ];
        for (sc, plain_id, ext_id) in pairs {
            assert_eq!(key_id(sc, false), Some(plain_id), "{sc:#x}");
            assert_eq!(key_id(sc, true), Some(ext_id), "E0 {sc:#x}");
        }
    }

    #[test]
    fn modifiers_and_meta() {
        assert_eq!(key_id(0x2A, false), Some("ShiftLeft"));
        assert_eq!(key_id(0x36, false), Some("ShiftRight"));
        assert_eq!(key_id(0x5B, true), Some("MetaLeft"));
        assert_eq!(key_id(0x5C, true), Some("MetaRight"));
        assert_eq!(key_id(0x5D, true), Some("ContextMenu"));
    }

    #[test]
    fn function_keys_f1_to_f24() {
        let f: Vec<_> = [
            0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x57, 0x58, 0x64, 0x65,
            0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x76,
        ]
        .into_iter()
        .map(|sc| key_id(sc, false).unwrap())
        .collect();
        let expected: Vec<String> = (1..=24).map(|n| format!("F{n}")).collect();
        assert_eq!(f, expected);
    }

    #[test]
    fn iso_and_international_keys() {
        assert_eq!(key_id(0x56, false), Some("IntlBackslash"));
        assert_eq!(key_id(0x73, false), Some("IntlRo"));
        assert_eq!(key_id(0x7D, false), Some("IntlYen"));
        assert_eq!(key_id(0x54, false), Some("PrintScreen"), "Alt+SysRq");
    }

    #[test]
    fn unknown_codes_are_none() {
        assert_eq!(key_id(0x00, false), None);
        assert_eq!(key_id(0x55, false), None);
        assert_eq!(key_id(0x01, true), None);
        assert_eq!(key_id(0xFF, false), None);
    }

    #[test]
    fn all_key_ids_are_unique_and_complete() {
        let ids = all_key_ids();
        // A full ISO keyboard's ids must all be producible.
        for id in [
            "Escape",
            "Backquote",
            "IntlBackslash",
            "NumpadEnter",
            "Pause",
            "PrintScreen",
            "ScrollLock",
            "NumLock",
            "ContextMenu",
            "F24",
        ] {
            assert!(ids.contains(&id), "{id}");
        }
        let mut sorted = ids.clone();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len());
    }

    #[test]
    fn vkey_fallback() {
        assert_eq!(key_id_from_vkey(0x57), Some("KeyW"));
        assert_eq!(key_id_from_vkey(0x30), Some("Digit0"));
        assert_eq!(key_id_from_vkey(0x7B), Some("F12"));
        assert_eq!(key_id_from_vkey(0xA1), Some("ShiftRight"));
        assert_eq!(
            key_id_from_vkey(0x10),
            None,
            "generic VK_SHIFT is ambiguous"
        );
    }
}
