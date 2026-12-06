//! Input capture for inputviz.
//!
//! * [`keymap`], [`keyboard`], [`mouse`]: platform-independent decoding of
//!   Raw Input packets (scancodes → key ids, button/wheel/motion), unit-tested
//!   on every OS.
//! * [`device`]: device identification, layout auto-detect heuristic, the
//!   "learn my keyboard" helper and the input filter.
//! * [`aggregate`]: turns [`InputEvent`]s into protocol messages. Key and
//!   button changes pass straight through (with auto-repeat removed); mouse
//!   motion and wheel are summed into frames.
//! * [`simulate`]: a fake input source for development and CI. It never
//!   touches the OS input APIs.
//! * `win32` (Windows only): the Raw Input thread. The only place in the
//!   project where `unsafe` is allowed.
//!
//! [`InputEvent`]: shared::InputEvent
#![deny(unsafe_code)]

pub mod aggregate;
pub mod device;
pub mod keyboard;
pub mod keymap;
pub mod mouse;
pub mod simulate;
#[cfg(windows)]
pub mod win32;

use std::sync::{Arc, RwLock};

pub use aggregate::Aggregator;
pub use device::CaptureFilter;

/// Live-editable capture filter shared with the capture thread.
pub type SharedFilter = Arc<RwLock<CaptureFilter>>;
