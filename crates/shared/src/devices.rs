//! Input device information, as shown in settings (`GET /api/devices`).

use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

/// Built-in keyboard layout ids.
pub mod layout_ids {
    pub const FULL_ANSI: &str = "full-104-ansi";
    pub const FULL_ISO: &str = "full-105-iso";
    pub const TKL: &str = "tkl";
    pub const SEVENTY_FIVE: &str = "75";
    pub const SIXTY: &str = "60";
    pub const WASD_COMPACT: &str = "wasd-compact";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Keyboard,
    Mouse,
}

/// What the keyboard reports about itself (`RID_DEVICE_INFO_KEYBOARD`).
/// Many USB keyboards report generic values (e.g. 101 or 264 keys).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardDetails {
    pub kb_type: u32,
    pub kb_subtype: u32,
    pub mode: u32,
    pub function_keys: u32,
    pub indicators: u32,
    pub total_keys: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSuggestion {
    /// One of [`layout_ids`].
    pub layout: String,
    /// False when the device data was unreliable and we fell back.
    pub confident: bool,
    /// Short human-readable explanation, shown in settings.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// Stable id across reboots and USB ports, e.g. `"VID_046D&PID_C33F&MI_00"`.
    /// Used as the key for saved per-keyboard layouts. Not unique between
    /// two identical keyboards (which is fine: same layout).
    pub id: String,
    /// Friendly name (HID product string) or a fallback like
    /// `"Keyboard (046D:C33F)"`.
    pub name: String,
    pub kind: DeviceKind,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    /// Remote desktop or other software device.
    pub is_virtual: bool,
    pub keyboard: Option<KeyboardDetails>,
    pub suggested_layout: Option<LayoutSuggestion>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevicesSnapshot {
    /// `"raw-input"`, `"simulated"` or `"none"`.
    pub source: String,
    pub devices: Vec<DeviceInfo>,
    /// [`DeviceInfo::id`] of the keyboard that most recently sent a key.
    pub active_keyboard: Option<String>,
    pub active_mouse: Option<String>,
    /// The system input language usually uses an ISO keyboard (extra key
    /// left of Z, tall Enter).
    pub iso_language: bool,
}

impl DevicesSnapshot {
    pub fn device(&self, id: &str) -> Option<&DeviceInfo> {
        self.devices.iter().find(|d| d.id == id)
    }
}

/// Written by the capture thread, read by the server.
pub type SharedDevices = Arc<RwLock<DevicesSnapshot>>;
