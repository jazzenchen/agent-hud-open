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
    if !asked() {
        return;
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
    .position(60., 60.);
    let built = crate::appearance::build(app, crate::shell::see_through(builder))
        .and_then(|window| window.show().map_err(|e| e.to_string()));
    if let Err(error) = built {
        eprintln!("Agent HUD glass lab: {error}");
    }
    host::watch(app);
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
