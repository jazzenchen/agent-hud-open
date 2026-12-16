//! Native right-click context menu for floating HUD windows.
use agent_hud_runtime::l10n::{self, tr_in};
use std::sync::{Mutex, PoisonError};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    Manager,
};

use super::{owner_for_window, HudWindows};

/// Keeps the most recently shown HUD context menu alive across async menu
/// backends (such as GTK) until the user activates or dismisses it.
#[derive(Default)]
pub struct HudContextMenu(Mutex<Option<Menu<tauri::Wry>>>);

#[tauri::command]
pub async fn hud_context_menu(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    windows: tauri::State<'_, HudWindows>,
) -> Result<(), String> {
    let shared = owner_for_window(&windows.0, &window)?;
    tauri::async_runtime::spawn_blocking(move || {
        {
            let state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            shared.ensure_connected()?;
            if state.drag.is_some() {
                return Ok(());
            }
        }
        let language = l10n::current();
        let menu = Menu::new(&app).map_err(|error| error.to_string())?;
        let items: [(&str, &str); 1] = [("hud-context-hide", "Hide HUD")];
        for (id, label) in items {
            menu.append(
                &MenuItem::with_id(&app, id, tr_in(language, label), true, None::<&str>)
                    .map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?;
        }
        menu.append(&PredefinedMenuItem::separator(&app).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
        for (id, label) in [
            ("hud-context-statistics", "Statistics…"),
            ("hud-context-settings", "Settings…"),
        ] {
            menu.append(
                &MenuItem::with_id(&app, id, tr_in(language, label), true, None::<&str>)
                    .map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?;
        }
        menu.append(&PredefinedMenuItem::separator(&app).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
        menu.append(
            &MenuItem::with_id(
                &app,
                "hud-context-quit",
                tr_in(language, "Quit"),
                true,
                None::<&str>,
            )
            .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        if let Some(holder) = app.try_state::<HudContextMenu>() {
            *holder.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(menu.clone());
        }
        window.popup_menu(&menu).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("HUD context menu failed: {error}"))?
}
