//! Input events → aggregated protocol messages → broadcast to pages.

use std::time::Duration;

use input_core::Aggregator;
use shared::{InputEvent, ServerMessage};
use tokio::sync::{broadcast, mpsc, watch};
use tokio::time::MissedTickBehavior;

/// Motion frame interval (~120 Hz).
pub const FRAME_INTERVAL: Duration = Duration::from_micros(8_333);

/// Run until the event source ends *and* nobody can unpause any more.
///
/// * Key/button changes are broadcast as soon as they arrive.
/// * Mouse motion and wheel are summed and broadcast once per frame.
/// * While paused, events are dropped (not queued) and held state is
///   cleared, so nothing typed during a pause ever reaches a page.
pub async fn run(
    mut events: mpsc::UnboundedReceiver<InputEvent>,
    out: broadcast::Sender<ServerMessage>,
    mut paused: watch::Receiver<bool>,
) {
    let mut agg = Aggregator::new();
    let mut emitted = Vec::new();
    let mut tick = tokio::time::interval(FRAME_INTERVAL);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut is_paused = *paused.borrow_and_update();
    let mut events_open = true;
    let mut pause_open = true;

    while events_open || pause_open {
        tokio::select! {
            ev = events.recv(), if events_open => match ev {
                Some(ev) if !is_paused => {
                    agg.push(ev, &mut emitted);
                    for msg in emitted.drain(..) {
                        // No receivers is fine: nobody is watching.
                        let _ = out.send(msg);
                    }
                }
                Some(_) => {}
                None => events_open = false,
            },
            changed = paused.changed(), if pause_open => {
                if changed.is_err() {
                    pause_open = false;
                    continue;
                }
                let now = *paused.borrow_and_update();
                if now != is_paused {
                    is_paused = now;
                    agg.reset();
                    tracing::info!(paused = now, "privacy pause changed");
                    let _ = out.send(ServerMessage::Paused { paused: now });
                }
            },
            _ = tick.tick() => {
                if !is_paused {
                    if let Some(msg) = agg.flush() {
                        let _ = out.send(msg);
                    }
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn keys_pass_motion_batches_pause_drops() {
        let (ev_tx, ev_rx) = mpsc::unbounded_channel();
        let (out_tx, mut out_rx) = broadcast::channel(64);
        let (pause_tx, pause_rx) = watch::channel(false);
        let task = tokio::spawn(run(ev_rx, out_tx, pause_rx));

        ev_tx
            .send(InputEvent::KeyDown { key: "KeyW".into() })
            .unwrap();
        for _ in 0..10 {
            ev_tx.send(InputEvent::MouseMove { dx: 1, dy: 2 }).unwrap();
        }
        assert_eq!(
            out_rx.recv().await.unwrap(),
            ServerMessage::Key {
                key: "KeyW".into(),
                down: true
            }
        );
        // Motion arrives as one (or a few) summed frames totalling 10/20.
        let (mut sx, mut sy) = (0, 0);
        while (sx, sy) != (10, 20) {
            match out_rx.recv().await.unwrap() {
                ServerMessage::Motion { dx, dy, .. } => {
                    sx += dx;
                    sy += dy;
                }
                other => panic!("unexpected {other:?}"),
            }
        }

        pause_tx.send(true).unwrap();
        assert_eq!(
            out_rx.recv().await.unwrap(),
            ServerMessage::Paused { paused: true }
        );
        ev_tx
            .send(InputEvent::KeyDown { key: "KeyP".into() })
            .unwrap();
        ev_tx.send(InputEvent::MouseMove { dx: 5, dy: 5 }).unwrap();
        tokio::time::sleep(FRAME_INTERVAL * 3).await;
        assert!(out_rx.try_recv().is_err(), "nothing leaks while paused");

        pause_tx.send(false).unwrap();
        assert_eq!(
            out_rx.recv().await.unwrap(),
            ServerMessage::Paused { paused: false }
        );
        // W was held before the pause; the reset means pressing it again
        // after resuming shows up as a fresh key-down.
        ev_tx
            .send(InputEvent::KeyDown { key: "KeyW".into() })
            .unwrap();
        assert_eq!(
            out_rx.recv().await.unwrap(),
            ServerMessage::Key {
                key: "KeyW".into(),
                down: true
            }
        );

        drop(ev_tx);
        drop(pause_tx);
        tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .expect("pipeline ends when inputs close")
            .unwrap();
    }
}
