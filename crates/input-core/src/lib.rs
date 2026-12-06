//! Input capture for inputviz.
//!
//! * [`aggregate`]: turns raw [`InputEvent`]s into protocol messages. Key and
//!   button changes pass straight through (with auto-repeat removed); mouse
//!   motion and wheel are summed into frames.
//! * [`simulate`]: a fake input source for development and CI. It never
//!   touches the OS input APIs.
//! * Windows Raw Input capture arrives in Milestone 2, behind `cfg(windows)`.
//!
//! [`InputEvent`]: shared::InputEvent
#![deny(unsafe_code)]

pub mod aggregate;
pub mod simulate;

pub use aggregate::Aggregator;
