//! The glass lab on Linux: no system glass to lay.
pub(super) fn apply(
    _window: &tauri::WebviewWindow,
    _options: super::LabOptions,
) -> Result<String, String> {
    Err("No system glass on Linux".into())
}

pub(super) fn watch(_app: &tauri::AppHandle) {}

/// Nothing of the lab's outlives it here.
pub(super) fn closed(_app: &tauri::AppHandle) {}
