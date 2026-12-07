//! Device identification, layout auto-detection and input filtering.
//! All pure logic; the Win32 layer feeds it data.

use std::collections::HashSet;

use shared::devices::{layout_ids, DeviceKind, KeyboardDetails, LayoutSuggestion};

/// What we can learn from a Raw Input device name (its device interface
/// path), e.g. `\\?\HID#VID_046D&PID_C33F&MI_00#8&2a3b&0&0000#{884b96c3-…}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPath {
    pub stable_id: String,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    pub is_virtual: bool,
}

/// Parse a device path into a stable id and VID/PID.
///
/// The second `#`-separated segment identifies the hardware (VID, PID,
/// interface, collection) without the USB-port-specific instance part, so
/// it survives reboots and replugging into another port.
pub fn parse_device_path(path: &str) -> ParsedPath {
    let segments: Vec<&str> = path.split('#').collect();
    let hardware = segments.get(1).copied().unwrap_or(path);
    let upper = hardware.to_ascii_uppercase();
    let (vendor_id, product_id) = parse_vid_pid(&upper);
    let bus = segments
        .first()
        .map(|s| s.trim_start_matches(r"\\?\").to_ascii_uppercase())
        .unwrap_or_default();
    let is_virtual = bus == "ROOT"
        || upper.contains("RDP_KBD")
        || upper.contains("RDP_MOU")
        || (vendor_id.is_none() && bus != "HID" && bus != "ACPI");
    let stable_id = if upper.is_empty() {
        "unknown".to_owned()
    } else {
        upper
    };
    ParsedPath {
        stable_id,
        vendor_id,
        product_id,
        is_virtual,
    }
}

/// Handles both USB (`VID_046D&PID_C33F`) and Bluetooth
/// (`…_VID&0002046D_PID&B35B`) spellings.
fn parse_vid_pid(s: &str) -> (Option<u16>, Option<u16>) {
    fn hex_after(s: &str, tag: &str, skip: usize) -> Option<u16> {
        let start = s.find(tag)? + tag.len() + skip;
        let digits = s.get(start..start + 4)?;
        u16::from_str_radix(digits, 16).ok()
    }
    let vid = hex_after(s, "VID_", 0).or_else(|| hex_after(s, "VID&", 4));
    let pid = hex_after(s, "PID_", 0).or_else(|| hex_after(s, "PID&", 0));
    (vid, pid)
}

/// Guess the layout from what the keyboard reports. Many keyboards report
/// generic counts (101, 102 or a nonsense value like 264), so anything
/// unclear falls back to full-size with `confident: false`.
pub fn suggest_layout(details: &KeyboardDetails, iso: bool) -> LayoutSuggestion {
    let full = if iso {
        layout_ids::FULL_ISO
    } else {
        layout_ids::FULL_ANSI
    };
    let total = details.total_keys;
    let (layout, confident, reason) = match total {
        0 => (
            full,
            false,
            "keyboard did not report a key count".to_owned(),
        ),
        131.. => (
            full,
            false,
            format!("reported key count ({total}) is not plausible"),
        ),
        104..=110 => (full, true, format!("reports {total} keys")),
        111..=130 => (full, false, format!("reports {total} keys (unusual)")),
        101..=103 => (
            full,
            false,
            format!("reports {total} keys, which most keyboards report regardless of size"),
        ),
        87..=88 => (layout_ids::TKL, true, format!("reports {total} keys")),
        82..=86 => (
            layout_ids::SEVENTY_FIVE,
            true,
            format!("reports {total} keys"),
        ),
        58..=68 => (layout_ids::SIXTY, true, format!("reports {total} keys")),
        1..=57 => (
            layout_ids::SIXTY,
            false,
            format!("reports only {total} keys"),
        ),
        _ => (
            full,
            false,
            format!("reports {total} keys, which doesn't match a common size"),
        ),
    };
    LayoutSuggestion {
        layout: layout.to_owned(),
        confident,
        reason,
    }
}

/// Does this input language (a Windows LANGID, the low word of an HKL)
/// usually come with an ISO keyboard? Only decides 104 vs 105 keys; when
/// unsure, answers false (ANSI).
pub fn is_iso_language(langid: u16) -> bool {
    match langid {
        0x0809 => true, // English (UK)
        0x1809 => true, // English (Ireland)
        _ => {
            let primary = langid & 0x3FF;
            matches!(
                primary,
                0x05 // Czech
                | 0x06 // Danish
                | 0x07 // German
                | 0x08 // Greek
                | 0x0A // Spanish
                | 0x0B // Finnish
                | 0x0C // French
                | 0x0E // Hungarian
                | 0x0F // Icelandic
                | 0x10 // Italian
                | 0x13 // Dutch
                | 0x14 // Norwegian
                | 0x16 // Portuguese
                | 0x1B // Slovak
                | 0x1D // Swedish
                | 0x1F // Turkish
                | 0x24 // Slovenian
                | 0x1A // Croatian / Serbian / Bosnian
                | 0x25 // Estonian
                | 0x26 // Latvian
                | 0x27 // Lithuanian
                | 0x2F // Macedonian
                | 0x18 // Romanian
                | 0x02 // Bulgarian
                | 0x83 // Corsican
                | 0x6E // Luxembourgish
            )
        }
    }
}

/// "Learn my keyboard": the settings page asks the user to press a few
/// keys (the key left of Z, a numpad key, Insert/Pause, an F key, an arrow).
/// Keys that *exist* tell us the size class; we can't learn from absence
/// alone, so the result is a suggestion the user confirms.
#[derive(Debug, Default)]
pub struct LayoutLearner {
    seen: HashSet<String>,
}

impl LayoutLearner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(&mut self, key_id: &str) {
        self.seen.insert(key_id.to_owned());
    }

    pub fn keys_seen(&self) -> usize {
        self.seen.len()
    }

    pub fn suggestion(&self) -> LayoutSuggestion {
        let has = |k: &str| self.seen.contains(k);
        let iso = has("IntlBackslash");
        let numpad = self.seen.iter().any(|k| k.starts_with("Numpad")) || has("NumLock");
        let tkl_cluster = ["Insert", "ScrollLock", "Pause"].iter().any(|k| has(k));
        let f_row = self
            .seen
            .iter()
            .any(|k| k.len() <= 3 && k.starts_with('F') && k[1..].parse::<u8>().is_ok());
        let arrows = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"]
            .iter()
            .any(|k| has(k));

        let (layout, reason) = if numpad {
            (
                if iso {
                    layout_ids::FULL_ISO
                } else {
                    layout_ids::FULL_ANSI
                },
                "you have a numpad",
            )
        } else if tkl_cluster {
            (
                layout_ids::TKL,
                "no numpad, but Insert/Scroll Lock/Pause exist",
            )
        } else if f_row || arrows {
            (
                layout_ids::SEVENTY_FIVE,
                "F keys or arrows, but no numpad or nav cluster",
            )
        } else {
            (layout_ids::SIXTY, "no F row, arrows, nav cluster or numpad")
        };
        LayoutSuggestion {
            layout: layout.to_owned(),
            // Needs a handful of keys before it means anything.
            confident: self.seen.len() >= 3,
            reason: reason.to_owned(),
        }
    }
}

/// Which devices' input to show. Shared with the capture thread; changed
/// from settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureFilter {
    /// Only show keys from the keyboard with this stable id.
    pub only_keyboard: Option<String>,
    /// Only show mouse input from the mouse with this stable id.
    pub only_mouse: Option<String>,
    /// Ignore remote-desktop and other software devices.
    pub ignore_virtual: bool,
    /// Ignore injected input (no source device: on-screen keyboards, macro
    /// and remapping tools).
    pub ignore_injected: bool,
}

impl Default for CaptureFilter {
    fn default() -> Self {
        Self {
            only_keyboard: None,
            only_mouse: None,
            ignore_virtual: true,
            ignore_injected: false,
        }
    }
}

/// What the filter knows about an event's source device.
#[derive(Debug, Clone, Copy)]
pub enum Source<'a> {
    /// No device handle: synthesized by software.
    Injected,
    /// A handle we haven't enumerated (yet).
    Unknown,
    Known {
        id: &'a str,
        is_virtual: bool,
    },
}

impl CaptureFilter {
    pub fn allows(&self, kind: DeviceKind, source: Source<'_>) -> bool {
        let only = match kind {
            DeviceKind::Keyboard => self.only_keyboard.as_deref(),
            DeviceKind::Mouse => self.only_mouse.as_deref(),
        };
        match source {
            Source::Injected => !self.ignore_injected && only.is_none(),
            Source::Unknown => only.is_none(),
            Source::Known { id, is_virtual } => {
                if is_virtual && self.ignore_virtual {
                    return false;
                }
                only.map_or(true, |want| want == id)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_path() {
        let p = parse_device_path(
            r"\\?\HID#VID_046D&PID_C33F&MI_00#8&2a3b4c5d&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91e6bf6}",
        );
        assert_eq!(p.stable_id, "VID_046D&PID_C33F&MI_00");
        assert_eq!(p.vendor_id, Some(0x046D));
        assert_eq!(p.product_id, Some(0xC33F));
        assert!(!p.is_virtual);
    }

    #[test]
    fn stable_id_ignores_usb_port_instance() {
        let a = parse_device_path(r"\\?\HID#VID_1532&PID_0084&MI_01&Col02#7&aaaa&0&0001#{guid}");
        let b = parse_device_path(r"\\?\HID#VID_1532&PID_0084&MI_01&Col02#9&bbbb&0&0001#{guid}");
        assert_eq!(a.stable_id, b.stable_id);
        assert_eq!(a.stable_id, "VID_1532&PID_0084&MI_01&COL02");
    }

    #[test]
    fn bluetooth_path() {
        let p = parse_device_path(
            r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002046d_PID&b35b&Col01#9&1234&0&0000#{guid}",
        );
        assert_eq!(p.vendor_id, Some(0x046D));
        assert_eq!(p.product_id, Some(0xB35B));
        assert!(!p.is_virtual);
    }

    #[test]
    fn rdp_and_root_devices_are_virtual() {
        assert!(parse_device_path(r"\\?\Root#RDP_KBD#0000#{guid}").is_virtual);
        assert!(parse_device_path(r"\\?\Root#RDP_MOU#0000#{guid}").is_virtual);
        assert!(parse_device_path(r"\\?\SWD#Something#1#{guid}").is_virtual);
    }

    #[test]
    fn ps2_keyboard_is_not_virtual() {
        let p = parse_device_path(r"\\?\ACPI#PNP0303#4&1d401fb5&0#{guid}");
        assert!(!p.is_virtual);
        assert_eq!(p.stable_id, "PNP0303");
    }

    #[test]
    fn garbage_path_does_not_panic() {
        for s in ["", "#", "##", r"\\?\", "VID_", "VID_zz", "HID#VID_04"] {
            let _ = parse_device_path(s);
        }
    }

    fn kb(total: u32, fk: u32) -> KeyboardDetails {
        KeyboardDetails {
            kb_type: 4,
            function_keys: fk,
            total_keys: total,
            ..Default::default()
        }
    }

    #[test]
    fn heuristic_sizes() {
        let s = |t, iso| suggest_layout(&kb(t, 12), iso);
        assert_eq!(s(104, false).layout, "full-104-ansi");
        assert!(s(104, false).confident);
        assert_eq!(s(105, true).layout, "full-105-iso");
        assert_eq!(s(87, false).layout, "tkl");
        assert_eq!(s(88, true).layout, "tkl");
        assert_eq!(s(84, false).layout, "75");
        assert_eq!(s(68, false).layout, "60");
        assert_eq!(s(61, false).layout, "60");
        assert!(s(61, false).confident);
    }

    #[test]
    fn heuristic_falls_back_to_full_when_unsure() {
        for total in [0, 101, 102, 264, 95, 75, 1000] {
            let sug = suggest_layout(&kb(total, 12), false);
            assert_eq!(sug.layout, "full-104-ansi", "total={total}");
            assert!(!sug.confident, "total={total}");
        }
        assert_eq!(suggest_layout(&kb(264, 12), true).layout, "full-105-iso");
    }

    #[test]
    fn iso_languages() {
        assert!(!is_iso_language(0x0409), "US English");
        assert!(is_iso_language(0x0809), "UK English");
        assert!(!is_iso_language(0x0C09), "Australian English");
        assert!(is_iso_language(0x0407), "German");
        assert!(is_iso_language(0x0807), "Swiss German");
        assert!(is_iso_language(0x040C), "French");
        assert!(is_iso_language(0x041D), "Swedish");
        assert!(!is_iso_language(0x0411), "Japanese (JIS, not ISO)");
        assert!(!is_iso_language(0x0412), "Korean");
    }

    #[test]
    fn learner() {
        let mut l = LayoutLearner::new();
        assert_eq!(l.suggestion().layout, "60");
        assert!(!l.suggestion().confident);
        for k in ["KeyQ", "Digit1", "F5"] {
            l.observe(k);
        }
        assert_eq!(l.suggestion().layout, "75");
        assert!(l.suggestion().confident);
        l.observe("Insert");
        assert_eq!(l.suggestion().layout, "tkl");
        l.observe("Numpad5");
        assert_eq!(l.suggestion().layout, "full-104-ansi");
        l.observe("IntlBackslash");
        assert_eq!(l.suggestion().layout, "full-105-iso");
    }

    #[test]
    fn learner_does_not_treat_other_f_words_as_f_keys() {
        let mut l = LayoutLearner::new();
        l.observe("KeyF");
        assert_eq!(l.suggestion().layout, "60");
    }

    #[test]
    fn filter_defaults() {
        let f = CaptureFilter::default();
        let real = Source::Known {
            id: "A",
            is_virtual: false,
        };
        let rdp = Source::Known {
            id: "R",
            is_virtual: true,
        };
        assert!(f.allows(DeviceKind::Keyboard, real));
        assert!(!f.allows(DeviceKind::Keyboard, rdp), "virtual ignored");
        assert!(f.allows(DeviceKind::Keyboard, Source::Injected));
        assert!(f.allows(DeviceKind::Mouse, Source::Unknown));
    }

    #[test]
    fn filter_restrict_to_one_keyboard() {
        let f = CaptureFilter {
            only_keyboard: Some("A".into()),
            ..Default::default()
        };
        let a = Source::Known {
            id: "A",
            is_virtual: false,
        };
        let b = Source::Known {
            id: "B",
            is_virtual: false,
        };
        assert!(f.allows(DeviceKind::Keyboard, a));
        assert!(!f.allows(DeviceKind::Keyboard, b));
        assert!(!f.allows(DeviceKind::Keyboard, Source::Injected));
        assert!(!f.allows(DeviceKind::Keyboard, Source::Unknown));
        // Mouse is unaffected.
        assert!(f.allows(DeviceKind::Mouse, b));
    }

    #[test]
    fn filter_ignore_injected() {
        let f = CaptureFilter {
            ignore_injected: true,
            ..Default::default()
        };
        assert!(!f.allows(DeviceKind::Keyboard, Source::Injected));
        assert!(!f.allows(DeviceKind::Mouse, Source::Injected));
    }
}
