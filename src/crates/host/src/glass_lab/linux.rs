//! The glass lab on Linux: no system glass to lay.
pub(super) fn apply(
    _window: &tauri::WebviewWindow,
    _options: super::LabOptions,
) -> Result<String, String> {
    Err("No system glass on Linux".into())
}

pub(super) fn watch(_app: &tauri::AppHandle) {}

/// The comparison windows' glass steps are a Mac's question only.
pub(super) fn glass_hidden(_window: &tauri::WebviewWindow, _hidden: bool) -> Result<(), String> {
    Ok(())
}

pub(super) fn glass_size(_window: &tauri::WebviewWindow, _whole: bool) -> Result<(), String> {
    Ok(())
}

pub(super) fn reorder(_window: &tauri::WebviewWindow) -> Result<(), String> {
    Ok(())
}

/// The glass the comparison windows lay: none.
pub(super) const COMPARED_GLASS: &str = "none";
