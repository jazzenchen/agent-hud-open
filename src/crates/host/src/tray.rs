//! The menu bar item: the highest usage, the quota gradient and a menu of
//! every agent's windows and balances (Open's StatusItemController). The app
//! projects it from each snapshot itself; no window has to stay open for it.
use agent_hud_runtime::l10n::{self, tr_in};
use std::sync::{Mutex, PoisonError};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
};

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod compact;
mod icon;
#[cfg(target_os = "linux")]
#[path = "tray/linux.rs"]
mod platform_menu;
#[cfg(not(target_os = "linux"))]
#[path = "tray/flat.rs"]
mod platform_menu;
mod projection;
mod web;
use crate::extension::WebRoute;
use icon::status_icon;
pub(crate) use projection::project;
use projection::Presentation;

/// What the menu bar item shows now.
#[derive(Default)]
pub struct TrayState(Mutex<Option<Presentation>>);

pub fn install(app: &tauri::App) -> tauri::Result<()> {
    let initial = Presentation::default();
    let menu = make_menu(app.handle(), &initial)?;
    TrayIconBuilder::with_id("main")
        .icon(status_icon(&initial))
        .title(" —")
        .tooltip("Agent HUD · highest usage")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray-settings" => crate::auxiliary::show_settings_page(app, "settings".into()),
            "tray-statistics" => statistics(app),
            "tray-workbench" => crate::auxiliary::show_settings_page(app, "sessions".into()),
            "tray-web-local" => web::open(app, WebRoute::Local),
            "tray-web-tailscale" => web::open(app, WebRoute::Tailscale),
            "tray-web-remote" => web::open(app, WebRoute::Remote),
            "tray-update" => crate::coordinator::open_update_page(app),
            id if id.starts_with("tray-usage-") => crate::usage::select(app, id),
            "tray-quit" => app.exit(0),
            id if id.starts_with("tray-data-") => statistics(app),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn statistics(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = crate::auxiliary::show_statistics(&app) {
            eprintln!("Agent HUD Statistics: {error}");
        }
    });
}

/// Draws the menu bar item where it changed. Never on the UI thread: each
/// tray call waits for it.
pub(crate) fn apply(app: &tauri::AppHandle, state: Presentation) -> Result<(), String> {
    use tauri::Manager;
    let owner = app.state::<TrayState>();
    let mut shown = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    if shown.as_ref() == Some(&state) {
        return Ok(());
    }
    let tray = app
        .tray_by_id("main")
        .ok_or("The menu bar item is unavailable")?;
    let value = state.used_percent.map_or_else(
        || "—".into(),
        |value| {
            format!(
                "{}%",
                crate::vendors::quota_percent(value, state.remaining).round()
            )
        },
    );
    tray.set_icon(Some(status_icon(&state)))
        .map_err(|e| e.to_string())?;
    tray.set_title(Some(format!(" {value}")))
        .map_err(|e| e.to_string())?;
    let tooltip = if state.remaining {
        tr_in(
            state.language,
            "Agent HUD · lowest remaining quota: {{value}}",
        )
    } else {
        tr_in(state.language, "Agent HUD · highest usage: {{value}}")
    };
    tray.set_tooltip(Some(l10n::fill(&tooltip, &[("value", &value)])))
        .map_err(|e| e.to_string())?;
    tray.set_menu(Some(make_menu(app, &state).map_err(|e| e.to_string())?))
        .map_err(|e| e.to_string())?;
    tray.set_visible(state.visible).map_err(|e| e.to_string())?;
    *shown = Some(state);
    Ok(())
}

fn make_menu(app: &tauri::AppHandle, state: &Presentation) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    let language = state.language;
    if state.entries.is_empty() {
        menu.append(&MenuItem::with_id(
            app,
            "tray-empty",
            tr_in(language, "No agents enabled"),
            false,
            None::<&str>,
        )?)?;
    }
    platform_menu::append_entries(app, &menu, state)?;
    for (provider, label) in crate::usage::menu_items(app) {
        let usage = Submenu::with_id(app, format!("tray-usage-{provider}"), label, true)?;
        for (id, action) in [
            ("login", "Sign in…"),
            ("enable", "Enable usage reading"),
            ("disable", "Stop reading usage"),
        ] {
            usage.append(&MenuItem::with_id(
                app,
                format!("tray-usage-{provider}-{id}"),
                tr_in(language, action),
                true,
                None::<&str>,
            )?)?;
        }
        menu.append(&usage)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    if !state.web.is_empty() {
        let workbench = Submenu::with_id(
            app,
            "tray-workbench-menu",
            tr_in(language, "Open workbench"),
            true,
        )?;
        workbench.append(&MenuItem::with_id(
            app,
            "tray-workbench",
            tr_in(language, "Desktop app"),
            true,
            None::<&str>,
        )?)?;
        workbench.append(&PredefinedMenuItem::separator(app)?)?;
        for (route, route_state) in &state.web {
            workbench.append(&MenuItem::with_id(
                app,
                web::id(*route),
                web::title(language, *route, *route_state),
                route_state.opens(),
                None::<&str>,
            )?)?;
        }
        menu.append(&workbench)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        "tray-statistics",
        tr_in(language, "Statistics…"),
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "tray-settings",
        tr_in(language, "Settings…"),
        true,
        Some("CmdOrCtrl+,"),
    )?)?;
    // Open's AppUpdater.menuItems(): New Version… only while the product offers a
    // newer version. A native menu draws it in the menu's own ink, and has no tooltip
    // for the version, which Settings shows.
    if state.update.is_some() {
        menu.append(&MenuItem::with_id(
            app,
            "tray-update",
            tr_in(language, "New Version…"),
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        "tray-quit",
        tr_in(language, "Quit"),
        true,
        Some("CmdOrCtrl+Q"),
    )?)?;
    Ok(menu)
}

#[cfg(test)]
mod tests;
