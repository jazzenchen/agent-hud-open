//! The glass lab: a window inside Agent HUD for trying the system's glass
//! behind a page, opened at launch when AGENT_HUD_GLASS_LAB is set.
//! The lab's own page (index.html?window=glass-lab) in a see-through window
//! made as Statistics' is; its controls change the glass, the window and the
//! page live, through `glass_lab_apply`.
//! On a Mac every window's view tree, the app's own included, is written to
//! agenthud-glass-lab.log in the temp folder every 4 s.
use serde::Deserialize;
use tauri::{WebviewUrl, WebviewWindowBuilder};

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod host;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod host;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod host;

pub(crate) const LAB: &str = "glass-lab";

pub(crate) fn asked() -> bool {
    std::env::var_os("AGENT_HUD_GLASS_LAB").is_some()
}

pub(crate) fn open_if_asked(app: &tauri::AppHandle) {
    if asked() {
        if let Err(error) = open(app) {
            eprintln!("Agent HUD glass lab: {error}");
        }
    }
}

/// Opens the lab, or brings it forward when it is open already.
fn open(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(LAB) {
        window.unminimize().map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    // A plain title bar, to drag it by: the lab's page draws no drag area
    // of its own.
    let builder = WebviewWindowBuilder::new(
        app,
        LAB,
        WebviewUrl::App("index.html?window=glass-lab".into()),
    )
    .title("Glass lab · 玻璃实验室") // l10n-ignore
    .inner_size(1100., 760.)
    .center();
    let window = crate::appearance::build(app, crate::shell::see_through(builder))?;
    // Its glass, where it is a window of its own, goes when the lab does.
    let closing = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            host::closed(&closing);
        }
    });
    window.show().map_err(|e| e.to_string())?;
    host::watch(app);
    window.set_focus().map_err(|e| e.to_string())
}

/// Settings → Experimental: open the lab. Async, so the window is not made
/// inside a command that holds the main thread (which deadlocks on Windows).
#[tauri::command]
pub(crate) async fn open_glass_lab(app: tauri::AppHandle) -> Result<(), String> {
    open(&app)
}

/// What the lab's controls ask of the native window.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
// Some fields only a Mac's glass reads.
#[allow(dead_code)]
pub(crate) struct LabOptions {
    /// macOS: "none", "glass" (NSGlassEffectView), "visual"
    /// (NSVisualEffectView). Windows: "none", "acrylic", "mica", "tabbed",
    /// "blur".
    pub kind: String,
    /// NSGlassEffectView style: 0 regular, 1 clear.
    #[serde(default)]
    pub style: isize,
    /// NSVisualEffectView material and blending (0 behind window, 1 within).
    #[serde(default)]
    pub material: isize,
    #[serde(default)]
    pub blending: isize,
    /// The glass's own light or dark; None leaves it to the window.
    #[serde(default)]
    pub dark: Option<bool>,
    #[serde(default)]
    pub radius: f64,
    /// RGBA 0–1, laid as the glass's tint (Liquid Glass, Windows effects).
    #[serde(default)]
    pub tint: Option<[f64; 4]>,
    /// Inset of the glass from the window's edges, in points.
    #[serde(default)]
    pub inset: f64,
    /// The native window opaque (AppKit composes nothing behind it then).
    #[serde(default)]
    pub opaque: bool,
    /// Hide the web view's own backdrop layers and scroll pockets (macOS 26).
    #[serde(default)]
    pub hide_web_backdrops: bool,
    /// Where the glass goes on a Mac: "inside" the window, under its page, or
    /// a "window" of its own under it, as Statistics and the HUD lay it.
    #[serde(default)]
    pub attach: String,
}

/// Applies the lab's controls to the lab window. Answers the window's view
/// tree (macOS) or what was laid.
#[tauri::command]
pub(crate) fn glass_lab_apply(
    window: tauri::WebviewWindow,
    options: LabOptions,
) -> Result<String, String> {
    if window.label() != LAB {
        return Err("Only the glass lab window".into());
    }
    window
        .set_background_color(Some(tauri::window::Color(0, 0, 0, 0)))
        .map_err(|e| e.to_string())?;
    host::apply(&window, options)
}
