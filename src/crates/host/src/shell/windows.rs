//! Windows: the app keeps its taskbar entry, and the global shortcut is not
//! implemented yet (macOS uses ⌘⌥H to show Settings; the tray menu does here).

#[path = "windows/caption.rs"]
mod caption;
#[path = "windows/frame.rs"]
mod frame;
#[path = "windows/session.rs"]
mod session;

pub(crate) fn prepare(app: &tauri::AppHandle) -> Result<(), String> {
    session::install(app)
}

pub(crate) fn install(_app: &tauri::AppHandle) {}

pub(crate) fn window_opened(_window: &tauri::WebviewWindow) {}

pub(crate) fn windows_changed(_app: &tauri::AppHandle) {}

/// No Dock: Settings opens from the tray menu.
pub(crate) fn reopened(_event: &tauri::RunEvent) -> bool {
    false
}

/// The screen under the pointer, both in physical pixels here.
pub(crate) fn pointer_monitor(app: &tauri::AppHandle) -> Option<tauri::Monitor> {
    let pointer = app.cursor_position().ok()?;
    app.monitor_from_point(pointer.x, pointer.y).ok().flatten()
}

/// Statistics follows its screen's transparency here too: a transparent
/// window keeps its frame and lets the desktop through its client area.
pub(crate) const SEE_THROUGH: bool = true;

pub(crate) fn see_through<'a>(
    builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle> {
    builder.transparent(true)
}

/// WebView2 takes a background that is wholly clear or wholly solid,
/// nothing between. So a see-through window's native ground stays clear and
/// the page lays the ground's colour itself, as solid as the transparency
/// leaves it, as it does over glass on a Mac. With Frosted glass on, the
/// system's Acrylic goes behind the page; without it the window is simply
/// see-through. The title bar takes the page's light or dark: here the
/// theme is the window's own (a Mac's is the whole app's, so it is never set
/// there).
pub(crate) fn window_ground(
    window: &tauri::WebviewWindow,
    transparency: f64,
    dark: bool,
    glass: bool,
) -> bool {
    let see_through = transparency > 0.;
    let theme = if dark {
        tauri::Theme::Dark
    } else {
        tauri::Theme::Light
    };
    if let Err(error) = window.set_theme(Some(theme)) {
        eprintln!("Agent HUD window theme: {error}");
    }
    caption::paint(window, dark);
    let frosted = see_through && glass;
    let effects = frosted.then(|| {
        tauri::window::EffectsBuilder::new()
            .effect(tauri::window::Effect::Acrylic)
            .build()
    });
    if let Err(error) = window.set_effects(effects) {
        eprintln!("Agent HUD window glass: {error}");
    }
    // Acrylic lays its own frame; the cure for blur-behind's black edge
    // strips is only for the plainly see-through window.
    if !frosted {
        frame::lay(window, see_through);
    }
    see_through
}

/// The frosted glass Windows draws (Acrylic), behind Statistics and under
/// the HUD's pieces.
pub(crate) fn glass_available() -> Option<&'static str> {
    Some("frosted")
}

/// Acrylic is the window's own and follows its size.
pub(crate) fn window_resized(_window: &tauri::WebviewWindow) {}

pub(crate) fn toolbar_chrome<'a>(
    builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle> {
    builder
}

pub(crate) fn system_languages() -> Vec<String> {
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    // The UI language's name, such as "zh-TW" or "ja-JP".
    let mut name = [0u16; 85];
    let length = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut name), 0) };
    if length <= 1 {
        return Vec::new();
    }
    vec![String::from_utf16_lossy(&name[..length as usize - 1])]
}

/// A message box from a process that has not started Tauri yet.
pub(crate) fn alert(title: &str, body: &str, _ok: &str) {
    use windows::{
        core::HSTRING,
        Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK},
    };
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(body),
            &HSTRING::from(title),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

/// No shortcut for the clipboard window on this system yet.
pub(crate) const CLIP_SHORTCUT: bool = false;

pub(crate) fn clip_shortcut(_app: &tauri::AppHandle, _shortcut: Option<crate::inspect::Shortcut>) {}
