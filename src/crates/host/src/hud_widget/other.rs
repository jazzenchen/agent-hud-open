//! Desktop widgets are currently supported on macOS.
use serde_json::Value;

pub(super) fn open(_app: &tauri::AppHandle, _widget: &Value) -> Result<(), String> {
    Err("Desktop widgets are currently supported on macOS.".into())
}

pub(super) fn apply_layer(_app: &tauri::AppHandle, _widget: &Value) {}
