//! Raw-ish input events produced by an input source (Raw Input or the simulator).

use serde::{Deserialize, Serialize};

/// A mouse button. X1/X2 are the side ("back"/"forward") buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

impl MouseButton {
    pub const ALL: [MouseButton; 5] = [
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::X1,
        MouseButton::X2,
    ];
}

/// One input event, before aggregation.
///
/// Key ids are physical-key names in the style of the web `KeyboardEvent.code`
/// property (`"KeyW"`, `"ShiftLeft"`, `"NumpadEnter"`), derived from scancodes,
/// so they don't change with the keyboard language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    KeyDown {
        key: String,
    },
    KeyUp {
        key: String,
    },
    ButtonDown {
        button: MouseButton,
    },
    ButtonUp {
        button: MouseButton,
    },
    /// Relative motion in device counts (not pixels).
    MouseMove {
        dx: i32,
        dy: i32,
    },
    /// Wheel deltas. 120 = one notch. Positive `dy` = away from the user,
    /// positive `dx` = right.
    Wheel {
        dx: i32,
        dy: i32,
    },
    /// Release every held key and button. Sent by the capture layer when
    /// key-up events can no longer arrive (session locked, device removed).
    ReleaseAll,
}
