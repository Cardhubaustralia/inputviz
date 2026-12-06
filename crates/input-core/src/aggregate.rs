//! Event aggregation: raw events in, protocol messages out.

use std::collections::HashSet;

use shared::{InputEvent, MouseButton, ServerMessage};

/// Tracks held keys/buttons and accumulates motion between frames.
///
/// Feed every event to [`Aggregator::push`]; send whatever it returns right
/// away. Call [`Aggregator::flush`] on a fixed tick (~120 Hz) to get the summed
/// motion for that frame.
#[derive(Debug, Default)]
pub struct Aggregator {
    held_keys: HashSet<String>,
    held_buttons: HashSet<MouseButton>,
    dx: i64,
    dy: i64,
    wheel_x: i64,
    wheel_y: i64,
}

impl Aggregator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handle one event. Returns a message to send immediately, if any.
    ///
    /// Repeated key-downs for a key that is already held (keyboard
    /// auto-repeat) and key-ups for keys that are not held are dropped.
    pub fn push(&mut self, event: InputEvent) -> Option<ServerMessage> {
        match event {
            InputEvent::KeyDown { key } => {
                if self.held_keys.insert(key.clone()) {
                    Some(ServerMessage::Key { key, down: true })
                } else {
                    None
                }
            }
            InputEvent::KeyUp { key } => {
                if self.held_keys.remove(&key) {
                    Some(ServerMessage::Key { key, down: false })
                } else {
                    None
                }
            }
            InputEvent::ButtonDown { button } => self
                .held_buttons
                .insert(button)
                .then_some(ServerMessage::Button { button, down: true }),
            InputEvent::ButtonUp { button } => {
                self.held_buttons
                    .remove(&button)
                    .then_some(ServerMessage::Button {
                        button,
                        down: false,
                    })
            }
            InputEvent::MouseMove { dx, dy } => {
                self.dx += i64::from(dx);
                self.dy += i64::from(dy);
                None
            }
            InputEvent::Wheel { dx, dy } => {
                self.wheel_x += i64::from(dx);
                self.wheel_y += i64::from(dy);
                None
            }
        }
    }

    /// Take the motion accumulated since the last flush. Returns `None` when
    /// nothing moved, so idle frames cost nothing on the wire.
    pub fn flush(&mut self) -> Option<ServerMessage> {
        if self.dx == 0 && self.dy == 0 && self.wheel_x == 0 && self.wheel_y == 0 {
            return None;
        }
        let clamp = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let msg = ServerMessage::Motion {
            dx: clamp(self.dx),
            dy: clamp(self.dy),
            wheel_x: clamp(self.wheel_x),
            wheel_y: clamp(self.wheel_y),
        };
        self.dx = 0;
        self.dy = 0;
        self.wheel_x = 0;
        self.wheel_y = 0;
        Some(msg)
    }

    /// Forget all held state and pending motion (used when pausing). The
    /// clients clear their own display on a `paused` message, so no key-up
    /// messages are generated.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Number of keys currently held (for diagnostics; never the key names).
    pub fn held_key_count(&self) -> usize {
        self.held_keys.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down(k: &str) -> InputEvent {
        InputEvent::KeyDown { key: k.into() }
    }
    fn up(k: &str) -> InputEvent {
        InputEvent::KeyUp { key: k.into() }
    }

    #[test]
    fn auto_repeat_is_dropped() {
        let mut a = Aggregator::new();
        assert!(a.push(down("KeyW")).is_some());
        assert!(a.push(down("KeyW")).is_none());
        assert!(a.push(down("KeyW")).is_none());
        assert_eq!(
            a.push(up("KeyW")),
            Some(ServerMessage::Key {
                key: "KeyW".into(),
                down: false
            })
        );
        assert!(a.push(up("KeyW")).is_none(), "stray key-up is dropped");
    }

    #[test]
    fn buttons_track_held_state() {
        let mut a = Aggregator::new();
        let b = MouseButton::X2;
        assert!(a.push(InputEvent::ButtonDown { button: b }).is_some());
        assert!(a.push(InputEvent::ButtonDown { button: b }).is_none());
        assert!(a.push(InputEvent::ButtonUp { button: b }).is_some());
        assert!(a.push(InputEvent::ButtonUp { button: b }).is_none());
    }

    #[test]
    fn motion_is_summed_per_frame() {
        let mut a = Aggregator::new();
        assert_eq!(a.flush(), None, "idle frame sends nothing");
        for _ in 0..8 {
            assert!(a.push(InputEvent::MouseMove { dx: 2, dy: -1 }).is_none());
        }
        a.push(InputEvent::Wheel { dx: 0, dy: 120 });
        a.push(InputEvent::Wheel { dx: -120, dy: 120 });
        assert_eq!(
            a.flush(),
            Some(ServerMessage::Motion {
                dx: 16,
                dy: -8,
                wheel_x: -120,
                wheel_y: 240
            })
        );
        assert_eq!(a.flush(), None, "flush resets the accumulator");
    }

    #[test]
    fn motion_clamps_instead_of_overflowing() {
        let mut a = Aggregator::new();
        a.push(InputEvent::MouseMove {
            dx: i32::MAX,
            dy: i32::MIN,
        });
        a.push(InputEvent::MouseMove {
            dx: i32::MAX,
            dy: i32::MIN,
        });
        match a.flush() {
            Some(ServerMessage::Motion { dx, dy, .. }) => {
                assert_eq!(dx, i32::MAX);
                assert_eq!(dy, i32::MIN);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn reset_clears_everything() {
        let mut a = Aggregator::new();
        a.push(down("ShiftLeft"));
        a.push(InputEvent::MouseMove { dx: 5, dy: 5 });
        a.reset();
        assert_eq!(a.held_key_count(), 0);
        assert_eq!(a.flush(), None);
        // After a reset the same key can go down again.
        assert!(a.push(down("ShiftLeft")).is_some());
    }
}
