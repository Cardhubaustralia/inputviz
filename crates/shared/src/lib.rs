//! Types shared between the inputviz crates and (via JSON) the web overlay.
//!
//! Everything here is plain data: no I/O, no platform code. The JSON shape of
//! [`ServerMessage`] is the WebSocket protocol, documented in
//! `docs/ARCHITECTURE.md`. Changing it is a breaking change for the web pages,
//! so bump [`PROTOCOL_VERSION`] when you do.
#![forbid(unsafe_code)]

pub mod devices;
pub mod event;
pub mod protocol;

pub use event::{InputEvent, MouseButton};
pub use protocol::{ServerMessage, PROTOCOL_VERSION};

/// Application name, used for the health endpoint and the single-instance check.
pub const APP_NAME: &str = "inputviz";

/// Default port for the local overlay server.
pub const DEFAULT_PORT: u16 = 7878;
