//! The WebSocket protocol between the server and the overlay/settings pages.
//!
//! Every message is a JSON object with a `"type"` field. Field names are
//! camelCase so the JavaScript side reads naturally.

use serde::{Deserialize, Serialize};

use crate::MouseButton;

/// Bump when the message shapes change incompatibly.
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMessage {
    /// First message on every connection.
    #[serde(rename_all = "camelCase")]
    Hello {
        app: String,
        version: String,
        protocol: u32,
        paused: bool,
    },
    /// A key went down or up. Sent immediately, never batched.
    Key { key: String, down: bool },
    /// A mouse button went down or up. Sent immediately.
    Button { button: MouseButton, down: bool },
    /// Aggregated motion and wheel for one frame (~120 Hz). Only sent when
    /// something moved. Wheel values use 120 per notch.
    #[serde(rename_all = "camelCase")]
    Motion {
        dx: i32,
        dy: i32,
        wheel_x: i32,
        wheel_y: i32,
    },
    /// Privacy pause changed. When `paused` becomes true, clients must clear
    /// any pressed/held state immediately.
    Paused { paused: bool },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_message_json_shape() {
        let msg = ServerMessage::Key {
            key: "KeyW".into(),
            down: true,
        };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"type":"key","key":"KeyW","down":true}"#
        );
    }

    #[test]
    fn motion_message_uses_camel_case() {
        let msg = ServerMessage::Motion {
            dx: 3,
            dy: -2,
            wheel_x: 0,
            wheel_y: 120,
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(
            json,
            r#"{"type":"motion","dx":3,"dy":-2,"wheelX":0,"wheelY":120}"#
        );
        let back: ServerMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(back, msg);
    }

    #[test]
    fn button_message_lowercase() {
        let msg = ServerMessage::Button {
            button: MouseButton::X1,
            down: false,
        };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"type":"button","button":"x1","down":false}"#
        );
    }
}
