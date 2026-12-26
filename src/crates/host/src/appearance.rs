//! First-document appearance and the native surface underneath it.
use preference::Preference;
use serde_json::Value;
use std::sync::{Mutex, PoisonError};
use tauri::utils::config::WindowConfig;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};

mod preference;

pub(crate) struct Appearance(Mutex<Preference>);

fn saved_settings(demo: bool) -> Option<Value> {
    (!demo)
        .then(agent_hud_runtime::local_tools_directory)
        .transpose()
        .ok()
        .flatten()
        .and_then(|directory| std::fs::read(directory.join("settings.json")).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
}

impl Appearance {
    pub(crate) fn load(demo: bool) -> Self {
        // No Runtime or provider reads: only the same saved preference Core
        // will load. A missing/invalid file has Core's System default.
        let saved = saved_settings(demo);
        Self(Mutex::new(Preference::parse(
            saved
                .as_ref()
                .and_then(|value| value["settings"]["appearance"].as_str()),
        )))
    }
}

/// Whether `--silent` or `--background` was passed on the command line.
pub(crate) fn has_silent_flag(arguments: &[String]) -> bool {
    arguments
        .iter()
        .skip(1)
        .any(|arg| matches!(arg.as_str(), "--silent" | "--background"))
}

/// Whether the persisted `silentStart` setting is enabled.
pub(crate) fn saved_silent_start(demo: bool) -> bool {
    saved_settings(demo)
        .and_then(|value| value["settings"]["silentStart"].as_bool())
        .unwrap_or(false)
}

/// Whether the Settings window should stay closed at launch (tray and HUD
/// still start normally). Demo sessions always open their initial window.
pub(crate) fn silent_start(demo: bool, arguments: &[String]) -> bool {
    !demo && (has_silent_flag(arguments) || saved_silent_start(demo))
}

fn preference(app: &tauri::AppHandle) -> Preference {
    *app.state::<Appearance>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn remember(app: &tauri::AppHandle, settings: &Value) {
    *app.state::<Appearance>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner) =
        Preference::parse(settings["appearance"].as_str());
}

pub(crate) fn script(app: &tauri::AppHandle) -> String {
    format!(
        "{}\ninitializeAppearance({:?});",
        include_str!("../../../packages/app/src/lib/startup-theme-bootstrap.mjs"),
        preference(app).name(),
    )
}

pub(crate) fn defer_main(configs: &mut [WindowConfig]) -> Option<WindowConfig> {
    let config = configs
        .iter_mut()
        .find(|config| config.label == "main" && config.create)?;
    let initial = config.clone();
    config.create = false;
    Some(initial)
}

pub(crate) fn open_initial(
    app: &tauri::AppHandle,
    config: Option<&WindowConfig>,
) -> Result<(), String> {
    if let Some(config) = config {
        let builder = WebviewWindowBuilder::from_config(app, config).map_err(|e| e.to_string())?;
        // Settings' toolbar is in its title bar, as Statistics' is.
        let window = build(app, crate::shell::toolbar_chrome(builder))?;
        if config.visible {
            window.show().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Construct out of sight only while assigning the native background; show
/// immediately afterwards. Nothing waits for navigation, data or React.
pub(crate) fn build(
    app: &tauri::AppHandle,
    builder: WebviewWindowBuilder<'_, tauri::Wry, tauri::AppHandle>,
) -> Result<WebviewWindow, String> {
    let mut builder = builder.initialization_script(script(app)).visible(false);
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon).map_err(|e| e.to_string())?;
    }
    let window = builder.build().map_err(|e| e.to_string())?;
    crate::shell::window_created(&window);
    let system_light = window.theme().ok() == Some(tauri::Theme::Light);
    apply(&window, preference(app), system_light, 0.)?;
    Ok(window)
}

/// The native ground under the page: the look's colour, as solid as the
/// transparency leaves it.
fn apply(
    window: &WebviewWindow,
    preference: Preference,
    system_light: bool,
    transparency: f64,
) -> Result<(), String> {
    let (r, g, b, _) = preference.background(system_light);
    let color = tauri::window::Color(r, g, b, ground_alpha(transparency));
    window
        .set_background_color(Some(color))
        .map_err(|e| e.to_string())
}

/// How solid a ground is under a look's transparency (0 solid, 1 clear).
fn ground_alpha(transparency: f64) -> u8 {
    let solid = 1.
        - if transparency.is_finite() {
            transparency.clamp(0., 1.)
        } else {
            0.
        };
    (solid * 255.).round() as u8
}

/// The transparency a window's ground takes: Statistics follows the look of
/// its screen where the system can draw it; every other window stays solid.
fn window_transparency(label: &str, asked: Option<f64>) -> f64 {
    if crate::shell::SEE_THROUGH && label == "statistics" {
        asked
            .filter(|value| value.is_finite())
            .unwrap_or(0.)
            .clamp(0., 1.)
    } else {
        0.
    }
}

/// How a window's ground stands after a look was applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Ground {
    /// Its own colour, nothing behind it shows.
    Solid,
    /// The native ground lets the desktop through; the page draws none.
    Clear,
    /// The system's glass is behind the page, which lays the ground's colour
    /// over it.
    Glass,
    /// The page lays the ground's colour itself over a clear native ground,
    /// with no glass behind it (where the native ground is clear or solid
    /// only, as on Windows).
    Painted,
    /// Windows' Acrylic is behind the page, tinted with the look's own light
    /// or dark, and the page lays the ground's colour over it. Apart from
    /// Glass because the page's rules for it are Windows' own.
    Acrylic,
}

/// `laid`: the page lays the ground's colour itself; `glass`: the system's
/// glass that lies under it ("liquid" or "frosted"), if any.
fn ground(transparency: f64, laid: bool, glass: Option<&str>) -> Ground {
    match (transparency > 0., laid, glass) {
        (false, _, _) => Ground::Solid,
        (true, false, _) => Ground::Clear,
        (true, true, Some("frosted")) => Ground::Acrylic,
        (true, true, Some(_)) => Ground::Glass,
        (true, true, None) => Ground::Painted,
    }
}

/// React reports its resolved look too, including Match screen, and the
/// transparency of the screen the window is on. Never change the app-wide
/// native theme: other windows may be on differently styled screens. Answers
/// how the window's ground now stands, so the page knows what to draw of it.
#[tauri::command]
pub(crate) fn window_appearance(
    window: WebviewWindow,
    theme: String,
    transparency: Option<f64>,
    clear: Option<bool>,
    style: Option<String>,
) -> Result<Ground, String> {
    if !matches!(
        window.label(),
        "main" | "statistics" | crate::inspect::marking::LABEL
    ) {
        return Err(
            "Only Settings, Statistics and the markup window have a ground of their own".into(),
        );
    }
    if !matches!(theme.as_str(), "light" | "dark") {
        return Err("A resolved light or dark appearance is required".into());
    }
    let transparency = window_transparency(window.label(), transparency);
    // The glass's style: the regular glass, or the clear one (the default),
    // Liquid Glass's two on a Mac, Acrylic tinted or nearly not on Windows.
    let regular = match style.as_deref() {
        None | Some("clear") => false,
        Some("regular") => true,
        Some(_) => return Err("A glass style is regular or clear".into()),
    };
    let laid = window.label() == "statistics"
        && crate::shell::window_ground(
            &window,
            transparency > 0.,
            theme == "dark",
            clear.unwrap_or(false),
            regular,
        );
    // Where the page lays the colour, over glass or not, the native ground
    // is clear.
    apply(
        &window,
        Preference::parse(Some(&theme)),
        false,
        if laid { 1. } else { transparency },
    )?;
    let glass = crate::shell::glass_available().filter(|_| clear.unwrap_or(false));
    Ok(ground(transparency, laid, glass))
}

/// The glass this computer draws behind see-through windows and HUD pieces,
/// for Settings to offer its switch: "liquid" (Liquid Glass, macOS 26 and
/// later), "frosted" (Acrylic, Windows), or none.
#[tauri::command]
pub(crate) fn glass_available() -> Option<&'static str> {
    crate::shell::glass_available()
}

/// How tinted the person has set the system's own Liquid Glass, from 0 (its
/// clearest) to 1 (fully tinted), for the HUD's glass to start as see-through
/// as theirs; none where the system keeps no such setting.
#[tauri::command]
pub(crate) fn system_glass_tint() -> Option<f64> {
    crate::shell::glass_tint().map(|tint| tint.clamp(0., 1.))
}

#[cfg(test)]
#[path = "appearance/tests.rs"]
mod tests;
