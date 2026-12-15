//! Persistent macOS Desktop Widgets: borderless transparent windows pinned to
//! the desktop wallpaper layer (`desktop`) or floating above windows
//! (`floating`), saved from any HUD panel and one-click restorable back to any
//! screen's HUD.
use serde_json::Value;
use tauri::{LogicalSize, Manager, Size};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod other;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(target_os = "macos"))]
use other as platform;

pub(crate) fn is_widget(label: &str) -> bool {
    label.starts_with("widget-")
}

pub(crate) fn label_for(id: &str) -> String {
    let safe: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("widget-{safe}")
}

/// Open (or focus/update) the native desktop widget window for `widget`.
pub(crate) fn open(app: &tauri::AppHandle, widget: &Value) -> Result<(), String> {
    platform::open(app, widget)
}

/// Update an open widget window's layer (`desktop` vs `floating`).
pub(crate) fn apply_layer(app: &tauri::AppHandle, widget: &Value) {
    platform::apply_layer(app, widget);
}

/// Close and destroy an open widget window.
pub(crate) fn close(app: &tauri::AppHandle, id: &str) {
    let label = label_for(id);
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.destroy();
    }
}

/// Restore all saved desktop widgets on app startup (skipped in demo mode).
pub(crate) fn restore_all(app: &tauri::AppHandle, demo: bool) {
    if demo {
        return;
    }
    let widgets = app.state::<crate::presentation::Presentation>().widgets();
    for widget in widgets {
        if let Err(error) = open(app, &widget) {
            eprintln!("Agent HUD desktop widget restore: {error}");
        }
    }
}

#[tauri::command]
pub(crate) fn widget_resize(
    app: tauri::AppHandle,
    id: String,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let label = label_for(&id);
    let Some(window) = app.get_webview_window(&label) else {
        return Ok(());
    };
    let w = width.clamp(320.0, 960.0);
    let h = height.clamp(80.0, 1400.0);
    window
        .set_size(Size::Logical(LogicalSize::new(w, h)))
        .map_err(|e| e.to_string())
}
