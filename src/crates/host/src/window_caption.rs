//! Placement of the native caption buttons on Mac and the actions of
//! the custom caption on Windows.
use crate::inspect::marking;

/// Distance in points from the top of the full-size content view to the
/// middle of the window controls. AppKit owns their final placement.
#[tauri::command]
pub(crate) fn window_caption_center(window: tauri::WebviewWindow) -> Option<f64> {
    if window.label() != "main" {
        return None;
    }
    crate::shell::caption_center(&window)
}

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
