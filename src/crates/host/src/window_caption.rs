//! The caption buttons a window's page draws where the system's title bar
//! is gone (Windows): minimize, maximize or restore, close, and the snap
//! layouts its maximize button offers. One command, so the page needs no
//! window permissions of its own.
use crate::inspect::marking;

#[tauri::command]
pub(crate) fn window_caption(window: tauri::WebviewWindow, action: String) -> Result<(), String> {
    if !matches!(window.label(), "main" | "statistics" | marking::LABEL) {
        return Err(
            "Only Settings, Statistics and the markup window draw their own caption".into(),
        );
    }
    match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" => {
            if window.is_maximized().map_err(|e| e.to_string())? {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }
        // As the system's close button: the window's close handlers run.
        "close" => window.close(),
        "snap" => {
            crate::shell::snap_layouts(&window);
            Ok(())
        }
        _ => return Err("A caption action is minimize, maximize, close or snap".into()),
    }
    .map_err(|e| e.to_string())
}
