//! Fake input source (`--simulate`).
//!
//! Plays a looping script of key presses, clicks, wheel turns and mouse
//! circles. It uses no OS input APIs at all, so it runs on any platform:
//! use it to develop the web UI on Linux/macOS and to test the WebSocket
//! protocol in CI.

use std::f64::consts::TAU;
use std::time::Duration;

use shared::devices::{DeviceInfo, DeviceKind, DevicesSnapshot, KeyboardDetails};
use shared::{InputEvent, MouseButton};
use tokio::sync::mpsc::UnboundedSender;

/// How often simulated mouse samples are produced while "moving".
const MOUSE_TICK: Duration = Duration::from_millis(4);

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Event(InputEvent),
    Wait(Duration),
    /// Move the mouse in a circle for this long; `radius` is counts per tick.
    Circle {
        duration: Duration,
        radius: f64,
    },
    /// Move in a straight line at (dx, dy) counts per tick.
    Line {
        duration: Duration,
        dx: i32,
        dy: i32,
    },
}

fn key_down(k: &str) -> Step {
    Step::Event(InputEvent::KeyDown { key: k.into() })
}
fn key_up(k: &str) -> Step {
    Step::Event(InputEvent::KeyUp { key: k.into() })
}
fn wait(ms: u64) -> Step {
    Step::Wait(Duration::from_millis(ms))
}
fn tap(k: &str, hold_ms: u64) -> Vec<Step> {
    vec![key_down(k), wait(hold_ms), key_up(k)]
}
fn click(b: MouseButton, hold_ms: u64) -> Vec<Step> {
    vec![
        Step::Event(InputEvent::ButtonDown { button: b }),
        wait(hold_ms),
        Step::Event(InputEvent::ButtonUp { button: b }),
    ]
}
fn wheel(dx: i32, dy: i32) -> Step {
    Step::Event(InputEvent::Wheel { dx, dy })
}

/// One loop of the demo script (~10 s).
fn script() -> Vec<Step> {
    let mut s = Vec::new();
    // Hold W and strafe while sweeping the mouse in a circle.
    s.push(key_down("KeyW"));
    s.push(Step::Circle {
        duration: Duration::from_millis(1200),
        radius: 6.0,
    });
    s.extend(tap("KeyA", 300));
    s.extend(tap("KeyD", 300));
    s.push(key_up("KeyW"));
    s.push(wait(150));
    // Jump, crouch-slide, reload.
    s.extend(tap("Space", 120));
    s.push(key_down("ShiftLeft"));
    s.push(Step::Line {
        duration: Duration::from_millis(400),
        dx: 10,
        dy: 0,
    });
    s.extend(tap("KeyC", 250));
    s.push(key_up("ShiftLeft"));
    s.extend(tap("KeyR", 150));
    s.push(wait(200));
    // Fire bursts with recoil pull-down.
    for _ in 0..3 {
        s.push(Step::Event(InputEvent::ButtonDown {
            button: MouseButton::Left,
        }));
        s.push(Step::Line {
            duration: Duration::from_millis(200),
            dx: 0,
            dy: 4,
        });
        s.push(Step::Event(InputEvent::ButtonUp {
            button: MouseButton::Left,
        }));
        s.push(wait(120));
    }
    // Aim down sights, flick.
    s.push(Step::Event(InputEvent::ButtonDown {
        button: MouseButton::Right,
    }));
    s.push(Step::Line {
        duration: Duration::from_millis(120),
        dx: -40,
        dy: -12,
    });
    s.push(wait(300));
    s.push(Step::Event(InputEvent::ButtonUp {
        button: MouseButton::Right,
    }));
    // Weapon switch with the wheel, then side buttons and middle click.
    for _ in 0..3 {
        s.push(wheel(0, 120));
        s.push(wait(90));
    }
    for _ in 0..2 {
        s.push(wheel(0, -120));
        s.push(wait(90));
    }
    s.push(wheel(120, 0));
    s.push(wait(150));
    s.extend(click(MouseButton::X1, 150));
    s.extend(click(MouseButton::X2, 150));
    s.extend(click(MouseButton::Middle, 150));
    // Number row, Tab, Escape, an E0-extended key and a numpad key.
    for k in ["Digit1", "Digit2", "Digit3", "KeyQ", "KeyE", "KeyF", "KeyG"] {
        s.extend(tap(k, 110));
        s.push(wait(60));
    }
    s.extend(tap("Tab", 400));
    s.extend(tap("ControlRight", 120));
    s.extend(tap("NumpadEnter", 120));
    s.extend(tap("Escape", 120));
    s.push(wait(600));
    s
}

/// Device list shown in settings while simulating, so the UI has something
/// realistic to display on any OS.
pub fn devices_snapshot() -> DevicesSnapshot {
    let details = KeyboardDetails {
        kb_type: 4,
        kb_subtype: 0,
        mode: 1,
        function_keys: 12,
        indicators: 3,
        total_keys: 104,
    };
    let suggestion = crate::device::suggest_layout(&details, false);
    DevicesSnapshot {
        source: "simulated".into(),
        devices: vec![
            DeviceInfo {
                id: "SIMULATED_KEYBOARD".into(),
                name: "Simulated keyboard".into(),
                kind: DeviceKind::Keyboard,
                vendor_id: None,
                product_id: None,
                is_virtual: true,
                keyboard: Some(details),
                suggested_layout: Some(suggestion),
            },
            DeviceInfo {
                id: "SIMULATED_MOUSE".into(),
                name: "Simulated mouse".into(),
                kind: DeviceKind::Mouse,
                vendor_id: None,
                product_id: None,
                is_virtual: true,
                keyboard: None,
                suggested_layout: None,
            },
        ],
        active_keyboard: Some("SIMULATED_KEYBOARD".into()),
        active_mouse: Some("SIMULATED_MOUSE".into()),
        iso_language: false,
    }
}

/// Run the simulator until the receiving side of `tx` is dropped.
pub async fn run(tx: UnboundedSender<InputEvent>) {
    tracing::info!("simulated input source started");
    let script = script();
    let mut phase = 0.0_f64;
    loop {
        for step in &script {
            let ok = match step {
                Step::Event(ev) => tx.send(ev.clone()).is_ok(),
                Step::Wait(d) => {
                    tokio::time::sleep(*d).await;
                    !tx.is_closed()
                }
                Step::Circle { duration, radius } => {
                    let ticks = ticks(*duration);
                    let mut ok = true;
                    for _ in 0..ticks {
                        phase += TAU / ticks as f64;
                        let dx = (phase.cos() * radius).round() as i32;
                        let dy = (phase.sin() * radius).round() as i32;
                        ok &= tx.send(InputEvent::MouseMove { dx, dy }).is_ok();
                        tokio::time::sleep(MOUSE_TICK).await;
                    }
                    ok
                }
                Step::Line { duration, dx, dy } => {
                    let mut ok = true;
                    for _ in 0..ticks(*duration) {
                        ok &= tx.send(InputEvent::MouseMove { dx: *dx, dy: *dy }).is_ok();
                        tokio::time::sleep(MOUSE_TICK).await;
                    }
                    ok
                }
            };
            if !ok {
                tracing::info!("simulated input source stopped");
                return;
            }
        }
    }
}

fn ticks(d: Duration) -> u32 {
    (d.as_millis() / MOUSE_TICK.as_millis()).max(1) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every key/button pressed in one loop must be released by the end of
    /// it, otherwise the overlay would show stuck keys.
    #[test]
    fn script_releases_everything_it_presses() {
        let mut keys = HashSet::new();
        let mut buttons = HashSet::new();
        for step in script() {
            if let Step::Event(ev) = step {
                match ev {
                    InputEvent::KeyDown { key } => assert!(keys.insert(key)),
                    InputEvent::KeyUp { key } => assert!(keys.remove(&key)),
                    InputEvent::ButtonDown { button } => assert!(buttons.insert(button)),
                    InputEvent::ButtonUp { button } => assert!(buttons.remove(&button)),
                    _ => {}
                }
            }
        }
        assert!(keys.is_empty(), "stuck keys: {keys:?}");
        assert!(buttons.is_empty(), "stuck buttons: {buttons:?}");
    }

    #[test]
    fn script_uses_every_mouse_button() {
        let used: HashSet<_> = script()
            .into_iter()
            .filter_map(|s| match s {
                Step::Event(InputEvent::ButtonDown { button }) => Some(button),
                _ => None,
            })
            .collect();
        for b in MouseButton::ALL {
            assert!(used.contains(&b), "{b:?} never pressed");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn run_stops_when_receiver_dropped() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let handle = tokio::spawn(run(tx));
        // Receive a few events, then hang up.
        for _ in 0..5 {
            assert!(rx.recv().await.is_some());
        }
        drop(rx);
        tokio::time::timeout(Duration::from_secs(60), handle)
            .await
            .expect("simulator should stop")
            .unwrap();
    }
}
