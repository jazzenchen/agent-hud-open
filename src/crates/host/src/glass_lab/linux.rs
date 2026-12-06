//! The glass lab on Linux: no system glass to lay.
pub(super) fn apply(
    _window: &tauri::WebviewWindow,
    _options: super::LabOptions,
) -> Result<String, String> {
    Err("No system glass on Linux".into())
}

pub(super) fn watch(_app: &tauri::AppHandle) {}

/// Comparison window 5 is a Mac's question only.
pub(super) fn nest(_window: &tauri::WebviewWindow) -> Result<(), String> {
    Ok(())
}

/// The glass the comparison windows lay: none.
pub(super) const COMPARED_GLASS: &str = "none";
