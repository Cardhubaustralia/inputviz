//! Decoding `RAWMOUSE` packets into button, wheel and motion events.
//!
//! Platform-independent so it can be unit-tested anywhere.
//!
//! * Relative devices (normal mice): `lLastX`/`lLastY` are raw counts. These
//!   keep working in games that lock or recenter the cursor, unlike cursor
//!   position.
//! * Absolute devices (pen tablets, touch, remote desktop): coordinates are
//!   normalized to `0..=65535`. We diff successive samples per device and
//!   scale to pixels; a large jump (pen lifted and put down elsewhere) resets
//!   the baseline instead of producing a huge motion spike.

use std::collections::HashMap;

use shared::{InputEvent, MouseButton};

pub const MOUSE_MOVE_ABSOLUTE: u16 = 0x01;
pub const MOUSE_VIRTUAL_DESKTOP: u16 = 0x02;

pub const RI_MOUSE_LEFT_BUTTON_DOWN: u16 = 0x0001;
pub const RI_MOUSE_LEFT_BUTTON_UP: u16 = 0x0002;
pub const RI_MOUSE_RIGHT_BUTTON_DOWN: u16 = 0x0004;
pub const RI_MOUSE_RIGHT_BUTTON_UP: u16 = 0x0008;
pub const RI_MOUSE_MIDDLE_BUTTON_DOWN: u16 = 0x0010;
pub const RI_MOUSE_MIDDLE_BUTTON_UP: u16 = 0x0020;
pub const RI_MOUSE_BUTTON_4_DOWN: u16 = 0x0040;
pub const RI_MOUSE_BUTTON_4_UP: u16 = 0x0080;
pub const RI_MOUSE_BUTTON_5_DOWN: u16 = 0x0100;
pub const RI_MOUSE_BUTTON_5_UP: u16 = 0x0200;
pub const RI_MOUSE_WHEEL: u16 = 0x0400;
pub const RI_MOUSE_HWHEEL: u16 = 0x0800;

const BUTTONS: [(u16, u16, MouseButton); 5] = [
    (
        RI_MOUSE_LEFT_BUTTON_DOWN,
        RI_MOUSE_LEFT_BUTTON_UP,
        MouseButton::Left,
    ),
    (
        RI_MOUSE_RIGHT_BUTTON_DOWN,
        RI_MOUSE_RIGHT_BUTTON_UP,
        MouseButton::Right,
    ),
    (
        RI_MOUSE_MIDDLE_BUTTON_DOWN,
        RI_MOUSE_MIDDLE_BUTTON_UP,
        MouseButton::Middle,
    ),
    (
        RI_MOUSE_BUTTON_4_DOWN,
        RI_MOUSE_BUTTON_4_UP,
        MouseButton::X1,
    ),
    (
        RI_MOUSE_BUTTON_5_DOWN,
        RI_MOUSE_BUTTON_5_UP,
        MouseButton::X2,
    ),
];

/// The fields of `RAWMOUSE` that matter, plus the device handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawMouse {
    /// Opaque per-device key (the `hDevice` handle value).
    pub device: usize,
    pub flags: u16,
    pub button_flags: u16,
    /// Wheel delta (reinterpret as `i16`) when a wheel flag is set.
    pub button_data: u16,
    pub last_x: i32,
    pub last_y: i32,
}

/// Screen size in pixels, used to scale absolute coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenSize {
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Default)]
pub struct MouseDecoder {
    last_abs: HashMap<usize, (i32, i32)>,
}

impl MouseDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget absolute-position baselines (e.g. after a device change).
    pub fn reset(&mut self) {
        self.last_abs.clear();
    }

    /// Decode one packet, appending events to `out`. `screen` is the
    /// primary screen size, and `virtual_screen` is the whole virtual desktop
    /// (used when the device sets `MOUSE_VIRTUAL_DESKTOP`).
    pub fn decode(
        &mut self,
        raw: RawMouse,
        screen: ScreenSize,
        virtual_screen: ScreenSize,
        out: &mut Vec<InputEvent>,
    ) {
        // Motion first, so a click lands where the pointer moved to.
        if raw.flags & MOUSE_MOVE_ABSOLUTE != 0 {
            let area = if raw.flags & MOUSE_VIRTUAL_DESKTOP != 0 {
                virtual_screen
            } else {
                screen
            };
            if let Some((dx, dy)) = self.absolute_delta(raw, area) {
                out.push(InputEvent::MouseMove { dx, dy });
            }
        } else if raw.last_x != 0 || raw.last_y != 0 {
            out.push(InputEvent::MouseMove {
                dx: raw.last_x,
                dy: raw.last_y,
            });
        }

        let f = raw.button_flags;
        for (down_flag, up_flag, button) in BUTTONS {
            if f & down_flag != 0 {
                out.push(InputEvent::ButtonDown { button });
            }
            if f & up_flag != 0 {
                out.push(InputEvent::ButtonUp { button });
            }
        }

        let delta = i32::from(raw.button_data as i16);
        if f & RI_MOUSE_WHEEL != 0 && delta != 0 {
            out.push(InputEvent::Wheel { dx: 0, dy: delta });
        }
        if f & RI_MOUSE_HWHEEL != 0 && delta != 0 {
            out.push(InputEvent::Wheel { dx: delta, dy: 0 });
        }
    }

    fn absolute_delta(&mut self, raw: RawMouse, area: ScreenSize) -> Option<(i32, i32)> {
        let now = (raw.last_x, raw.last_y);
        let prev = self.last_abs.insert(raw.device, now)?;
        let ndx = i64::from(now.0) - i64::from(prev.0);
        let ndy = i64::from(now.1) - i64::from(prev.1);
        // A jump of more than a quarter of the screen is a pen lift / RDP
        // reconnect, not motion.
        const JUMP: i64 = 65_536 / 4;
        if ndx.abs() > JUMP || ndy.abs() > JUMP {
            return None;
        }
        let dx = (ndx * i64::from(area.width.max(1)) / 65_536) as i32;
        let dy = (ndy * i64::from(area.height.max(1)) / 65_536) as i32;
        (dx != 0 || dy != 0).then_some((dx, dy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: ScreenSize = ScreenSize {
        width: 1920,
        height: 1080,
    };

    fn rel(dx: i32, dy: i32, buttons: u16, data: u16) -> RawMouse {
        RawMouse {
            device: 1,
            flags: 0,
            button_flags: buttons,
            button_data: data,
            last_x: dx,
            last_y: dy,
        }
    }

    fn decode(d: &mut MouseDecoder, raw: RawMouse) -> Vec<InputEvent> {
        let mut out = Vec::new();
        d.decode(raw, SCREEN, SCREEN, &mut out);
        out
    }

    #[test]
    fn relative_motion() {
        let mut d = MouseDecoder::new();
        assert_eq!(
            decode(&mut d, rel(5, -3, 0, 0)),
            vec![InputEvent::MouseMove { dx: 5, dy: -3 }]
        );
        assert!(decode(&mut d, rel(0, 0, 0, 0)).is_empty());
    }

    #[test]
    fn all_buttons() {
        let mut d = MouseDecoder::new();
        let downs = RI_MOUSE_LEFT_BUTTON_DOWN
            | RI_MOUSE_RIGHT_BUTTON_DOWN
            | RI_MOUSE_MIDDLE_BUTTON_DOWN
            | RI_MOUSE_BUTTON_4_DOWN
            | RI_MOUSE_BUTTON_5_DOWN;
        let ev = decode(&mut d, rel(0, 0, downs, 0));
        let expected: Vec<_> = MouseButton::ALL
            .into_iter()
            .map(|button| InputEvent::ButtonDown { button })
            .collect();
        assert_eq!(ev, expected);
        let ev = decode(&mut d, rel(0, 0, RI_MOUSE_BUTTON_5_UP, 0));
        assert_eq!(
            ev,
            vec![InputEvent::ButtonUp {
                button: MouseButton::X2
            }]
        );
    }

    #[test]
    fn down_and_up_in_one_packet_keep_order() {
        let mut d = MouseDecoder::new();
        let ev = decode(
            &mut d,
            rel(0, 0, RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_LEFT_BUTTON_UP, 0),
        );
        assert_eq!(
            ev,
            vec![
                InputEvent::ButtonDown {
                    button: MouseButton::Left
                },
                InputEvent::ButtonUp {
                    button: MouseButton::Left
                }
            ]
        );
    }

    #[test]
    fn wheel_is_signed() {
        let mut d = MouseDecoder::new();
        assert_eq!(
            decode(&mut d, rel(0, 0, RI_MOUSE_WHEEL, 120)),
            vec![InputEvent::Wheel { dx: 0, dy: 120 }]
        );
        assert_eq!(
            decode(&mut d, rel(0, 0, RI_MOUSE_WHEEL, (-120i16) as u16)),
            vec![InputEvent::Wheel { dx: 0, dy: -120 }]
        );
        assert_eq!(
            decode(&mut d, rel(0, 0, RI_MOUSE_HWHEEL, (-240i16) as u16)),
            vec![InputEvent::Wheel { dx: -240, dy: 0 }]
        );
        // High-resolution wheels send small deltas; keep them.
        assert_eq!(
            decode(&mut d, rel(0, 0, RI_MOUSE_WHEEL, 15)),
            vec![InputEvent::Wheel { dx: 0, dy: 15 }]
        );
    }

    #[test]
    fn motion_comes_before_buttons() {
        let mut d = MouseDecoder::new();
        let ev = decode(&mut d, rel(2, 2, RI_MOUSE_LEFT_BUTTON_DOWN, 0));
        assert_eq!(ev[0], InputEvent::MouseMove { dx: 2, dy: 2 });
    }

    fn abs(device: usize, x: i32, y: i32) -> RawMouse {
        RawMouse {
            device,
            flags: MOUSE_MOVE_ABSOLUTE,
            button_flags: 0,
            button_data: 0,
            last_x: x,
            last_y: y,
        }
    }

    #[test]
    fn absolute_devices_are_diffed_and_scaled() {
        let mut d = MouseDecoder::new();
        // First sample only sets the baseline.
        assert!(decode(&mut d, abs(7, 32_768, 32_768)).is_empty());
        // 1/64 of the range = 30 px wide, ~16.9 px tall.
        assert_eq!(
            decode(&mut d, abs(7, 32_768 + 1024, 32_768 + 1024)),
            vec![InputEvent::MouseMove { dx: 30, dy: 16 }]
        );
        // A different device has its own baseline.
        assert!(decode(&mut d, abs(8, 0, 0)).is_empty());
    }

    #[test]
    fn absolute_jumps_reset_instead_of_spiking() {
        let mut d = MouseDecoder::new();
        decode(&mut d, abs(1, 1000, 1000));
        assert!(decode(&mut d, abs(1, 60_000, 60_000)).is_empty());
        // Baseline moved to the new spot.
        assert_eq!(
            decode(&mut d, abs(1, 60_000 + 2048, 60_000)),
            vec![InputEvent::MouseMove { dx: 60, dy: 0 }]
        );
    }
}
