//! macOS: the Dock icon follows the open windows, ⌘⌥H shows Settings, the
//! clipboard window's shortcut calls it up, a Dock click reopens Settings,
//! and Statistics draws under a transparent title bar.
use tauri::Manager;

#[path = "macos_glass.rs"]
mod glass;
#[path = "macos_hotkey.rs"]
mod hotkey;
#[path = "macos_sight.rs"]
mod sight;

pub(crate) fn prepare(_app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

pub(crate) fn install(app: &tauri::AppHandle) {
    hotkey::install(app);
    windows_changed(app);
}

pub(crate) const CLIP_SHORTCUT: bool = true;

/// Holds the clipboard window's shortcut, or lets it go.
pub(crate) fn clip_shortcut(app: &tauri::AppHandle, shortcut: Option<crate::inspect::Shortcut>) {
    hotkey::set_clip(app, shortcut);
}

/// Settings, Statistics or a sign-in window is about to show: the app joins
/// the Dock and app switcher, and the window comes to the desktop in front of
/// the user. Without this, a window opened on another desktop (Space) takes
/// the user back to that desktop instead. From then on whether it is in
/// sight decides whether its page is active.
pub(crate) fn window_opened(window: &tauri::WebviewWindow) {
    let _ = window
        .app_handle()
        .set_activation_policy(tauri::ActivationPolicy::Regular);
    // Queued on the same main-thread channel as the show and focus that
    // follow, so the window has this behaviour before it is ordered front.
    let handle = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(pointer) = handle.ns_window() else {
            return;
        };
        if pointer.is_null() {
            return;
        }
        // The cloned Tauri window keeps the native window alive for this callback.
        let native = unsafe { &*pointer.cast::<objc2_app_kit::NSWindow>() };
        sight::watch(&handle, native);
        // Only an explicit open on another desktop needs a move. AppKit
        // completes it asynchronously; sight clears the flag on arrival.
        if !native.isOnActiveSpace() {
            native.setCollectionBehavior(
                native.collectionBehavior()
                    | objc2_app_kit::NSWindowCollectionBehavior::MoveToActiveSpace,
            );
        }
    });
}

/// Whether Settings, Statistics or a sign-in window can be seen, as its
/// occlusion state last said; one it has said nothing of yet is.
pub(crate) fn in_sight(label: &str) -> bool {
    sight::seen(label)
}

/// The app keeps a Dock icon while a regular window is open.
pub(crate) fn windows_changed(app: &tauri::AppHandle) {
    let any_open = app.webview_windows().iter().any(|(label, w)| {
        (matches!(label.as_str(), "main" | "statistics") || crate::web_sign_in::foreign(label))
            && (w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false))
    });
    let _ = app.set_activation_policy(if any_open {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    });
    // A closed or hidden window's glass is forgotten with it.
    let _ = app.run_on_main_thread(|| {
        if let Some(marker) = objc2::MainThreadMarker::new() {
            glass::prune(marker);
        }
    });
}

/// Statistics was resized: once its size has stayed put a moment, its glass
/// is laid again at the new size (a glass is made anew, never stretched).
pub(crate) fn window_resized(window: &tauri::WebviewWindow) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LATEST: AtomicU64 = AtomicU64::new(0);
    let this = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
    let held = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        if LATEST.load(Ordering::SeqCst) != this {
            return;
        }
        let refit = held.clone();
        let _ = held.run_on_main_thread(move || {
            let (Some(marker), Ok(pointer)) = (objc2::MainThreadMarker::new(), refit.ns_window())
            else {
                return;
            };
            if pointer.is_null() {
                return;
            }
            // SAFETY: the cloned window keeps its native window alive here.
            glass::refit(
                unsafe { &*pointer.cast::<objc2_app_kit::NSWindow>() },
                marker,
            );
        });
    });
}

/// A click on the Dock icon while no window is open.
pub(crate) fn reopened(event: &tauri::RunEvent) -> bool {
    matches!(event, tauri::RunEvent::Reopen { .. })
}

/// The screen under the pointer. Tauri gives the pointer in pixels at the
/// main screen's scale but finds a screen by points, so the pointer goes
/// back to points first; else a window lands on the wrong screen whenever
/// the main screen is Retina.
pub(crate) fn pointer_monitor(app: &tauri::AppHandle) -> Option<tauri::Monitor> {
    let pointer = app.cursor_position().ok()?;
    let scale = app.primary_monitor().ok().flatten()?.scale_factor();
    app.monitor_from_point(pointer.x / scale, pointer.y / scale)
        .ok()
        .flatten()
}

/// The native window lets what is behind it through wherever its background
/// colour does; the page draws nothing of its own there.
pub(crate) const SEE_THROUGH: bool = true;

pub(crate) fn see_through<'a>(
    builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle> {
    builder.transparent(true)
}

/// A window's ground lets the desktop through, or not. AppKit composes a
/// window it is told is opaque without what lies behind it, whatever alpha
/// its pixels carry (only a screenshot, composed again from the pixels,
/// shows them see-through), so the window is told, as the HUD's is. With
/// Clear glass on, where the system has Liquid Glass (macOS 26 and later),
/// the glass goes behind the page: the clear one, or the regular one. Answers whether the glass is there,
/// so the page lays its ground's colour over it; without it the native
/// ground carries the colour.
pub(crate) fn window_ground(
    window: &tauri::WebviewWindow,
    see_through: bool,
    dark: bool,
    clear: bool,
    regular: bool,
) -> bool {
    // Glass only with Clear glass on; without it the window is simply
    // see-through, its ground as solid as the transparency leaves it.
    let glassed = see_through && clear;
    let held = window.clone();
    let lay = move || {
        let (Some(marker), Ok(pointer)) = (objc2::MainThreadMarker::new(), held.ns_window()) else {
            return;
        };
        if pointer.is_null() {
            return;
        }
        // SAFETY: the cloned Tauri window keeps its native window alive for
        // this main-thread call; only its opacity and its glass change.
        let native = unsafe { &*pointer.cast::<objc2_app_kit::NSWindow>() };
        native.setOpaque(!see_through);
        glass::set(native, glassed, dark, !regular, marker);
        native.invalidateShadow();
    };
    if objc2::MainThreadMarker::new().is_some() {
        lay();
    } else if let Err(error) = window.run_on_main_thread(lay) {
        eprintln!("Agent HUD window ground: {error}");
    }
    glassed && glass::available()
}

/// Whether this Mac has Liquid Glass (macOS 26 and later), for Settings to
/// offer the clear glass.
pub(crate) fn glass_available() -> Option<&'static str> {
    glass::available().then_some("liquid")
}

/// The tint the person chose for Liquid Glass in System Settings →
/// Appearance (`NSGlassTintAmount` in the global domain, 0 at its clearest),
/// where this macOS keeps one and it has glass.
pub(crate) fn glass_tint() -> Option<f64> {
    if !glass::available() {
        return None;
    }
    let defaults = objc2_foundation::NSUserDefaults::standardUserDefaults();
    let key = objc2_foundation::NSString::from_str("NSGlassTintAmount");
    // A missing key reads as 0 through -doubleForKey:, so it is asked first.
    defaults.objectForKey(&key)?;
    let tint = defaults.doubleForKey(&key);
    tint.is_finite().then_some(tint)
}

pub(crate) fn caption_center(window: &tauri::WebviewWindow) -> Option<f64> {
    use objc2_app_kit::{NSWindow, NSWindowButton};
    let _main = objc2::MainThreadMarker::new()?;
    // The synchronous command keeps the window alive on the main thread.
    let native = unsafe { window.ns_window().ok()?.cast::<NSWindow>().as_ref() }?;
    let button = native.standardWindowButton(NSWindowButton::CloseButton)?;
    let rect = button.convertRect_toView(button.bounds(), None);
    Some(native.frame().size.height - rect.origin.y - rect.size.height / 2.0)
}

pub(crate) fn toolbar_chrome<'a>(
    builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle> {
    builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
}

/// The window's own buttons offer what they offer: nothing to show.
pub(crate) fn snap_layouts(_window: &tauri::WebviewWindow) {}

pub(crate) fn system_languages() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages()
        .iter()
        .map(|language| language.to_string())
        .collect()
}

/// An app-modal alert from a process that has not started Tauri yet.
pub(crate) fn alert(title: &str, body: &str, ok: &str) {
    use objc2_app_kit::{NSAlert, NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::{MainThreadMarker, NSString};
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("{title}: {body}");
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.activate();
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(body));
    alert.addButtonWithTitle(&NSString::from_str(ok));
    alert.runModal();
}
