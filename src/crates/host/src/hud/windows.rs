//! The Windows HUD host: a WebView2 window positioned in physical desktop
//! pixels, with Win32 button and modifier state. Geometry, hover and drag state
//! stay in the shared owner.
pub(super) use super::generic::{global_pointer, panel_builder, set_drag_cursor, shown};
use super::{HudMonitor, PointerKeys};
use crate::shell::hud_log;
#[path = "windows/backdrop.rs"]
mod backdrop;
#[path = "windows/displays.rs"]
mod displays;
#[path = "windows/page.rs"]
mod page;
#[path = "windows/place.rs"]
mod place;
pub(super) use displays::{measure_screens, screen};
pub(super) use place::place;

/// Windows reports global physical desktop pixels, with a per-window DPI scale.
pub(super) const GLOBAL_POINTS: bool = false;
pub(super) const COORDINATE_SPACE: &str = "monitor-scaled-physical-top-left";
/// The taskbar is a topmost window too: whichever was clicked last draws on top,
/// so an edge HUD rests beside it, inside the work area, never under it.
pub(super) fn dock_in_work_area() -> bool {
    true
}
/// The window keeps its whole canvas. One hanging from the right or bottom
/// edge grows by moving its top-left corner, and Windows shows the old
/// picture at the new corner until WebView2 has drawn again: the HUD jumped
/// aside as its panel began to open and blinked once it had closed (Open
/// #129). A transparent window hides nothing of the windows under it here.
pub(super) const WINDOW_FOLLOWS_DEPTH: bool = false;

/// Ignoring the cursor passes the whole window through. The pointer poll
/// hit-tests the interactive regions.
pub(super) fn set_ignore_cursor(
    window: &tauri::WebviewWindow,
    ignored: bool,
    _regions: &[super::InteractiveRegion],
) -> Result<(), String> {
    window
        .set_ignore_cursor_events(ignored)
        .map_err(|error| error.to_string())
}

pub(super) fn floating_drag() -> bool {
    false
}

pub(super) fn native_drag() -> bool {
    true
}

pub(super) fn fixed_canvas() -> bool {
    false
}

pub(super) fn live_pointer_origin() -> bool {
    false
}

/// A HUD here is on every desktop as it is, but after the displays change
/// (a screen unplugged, Open #251) Windows can stop showing a topmost window
/// that is still visible, on screen and drawn: only setting it topmost again
/// brings it back. So the HUD takes its place over the topmost windows again,
/// with its glass just under it. A hidden HUD stays hidden.
pub(super) fn rejoin_desktops(window: &tauri::WebviewWindow) {
    let Ok(hud) = hwnd(window) else {
        return;
    };
    let raw = hud.0 as isize;
    let rejoin = move || {
        use windows::Win32::UI::WindowsAndMessaging::{
            IsWindowVisible, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SWP_SHOWWINDOW,
        };
        let hud = windows::Win32::Foundation::HWND(raw as *mut core::ffi::c_void);
        // SAFETY: our own window, on the thread that owns it. It is shown
        // already, so SWP_SHOWWINDOW changes nothing but has it presented
        // again, as the report's recovery did.
        unsafe {
            if !IsWindowVisible(hud).as_bool() {
                return;
            }
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let _ = SetWindowPos(hud, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        }
        backdrop::restack(hud);
    };
    if let Err(error) = window.run_on_main_thread(rejoin) {
        eprintln!("Agent HUD topmost: {error}");
    }
}

/// Frosted glass (Acrylic) under a piece of the HUD, in a window of its own
/// just below the HUD's. Answers that the system has it, and false to a
/// glass asked to move with a tween.
pub(super) fn lay_glass(
    window: &tauri::WebviewWindow,
    key: String,
    shape: Option<super::glass::GlassShape>,
    dark: bool,
    clear: bool,
    visible: bool,
    motion: Option<super::glass::GlassMotion>,
) -> bool {
    let Ok(hud) = hwnd(window) else {
        return false;
    };
    let raw = hud.0 as isize;
    let scale = window.scale_factor().unwrap_or(1.);
    // Acrylic lies in a window of its own and can neither wait hidden nor
    // grow with a tween: a glass asked for hidden, or to grow, is taken away,
    // and laid when the page shows it where the tween ended.
    let grows = motion.is_some_and(|motion| motion.from.is_some());
    let shape = shape.filter(|_| visible && !grows);
    // Answers false to a glass asked to move: the page then keeps the piece
    // solid until it lays the glass where the tween ended.
    let moves = motion.is_some();
    let lay = move || {
        let hud = windows::Win32::Foundation::HWND(raw as *mut core::ffi::c_void);
        let glass = crate::shell::accent::Glass {
            dark,
            regular: !clear,
        };
        backdrop::lay(hud, &key, shape, glass, scale);
    };
    if let Err(error) = window.run_on_main_thread(lay) {
        eprintln!("Agent HUD glass: {error}");
        return false;
    }
    !moves
}

pub(super) fn edge_hud_unsupported() -> Option<&'static str> {
    None
}

/// Follows a new HUD window's page (page.rs), and notes the window's scale
/// changes (WM_DPICHANGED) in the HUD log (Open #296).
pub(super) fn watch_page(
    window: &tauri::WebviewWindow,
    on_event: std::sync::Arc<dyn Fn(super::recovery::PageEvent) + Send + Sync>,
) -> Result<(), String> {
    // A window with no handle yet still has its page followed; the log
    // names its screen unknown.
    let raw = hwnd(window).map_or(0, |hud| hud.0 as isize);
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::ScaleFactorChanged {
            scale_factor,
            new_inner_size: size,
            ..
        } = event
        {
            let hud = windows::Win32::Foundation::HWND(raw as *mut core::ffi::c_void);
            let screen = hud_log::screen_of(hud);
            let details = format!(
                "screen={screen} scale={scale_factor} size={}x{}",
                size.width, size.height
            );
            hud_log::record("hud-scale-changed", &details);
        }
    });
    page::watch_page(window, raw, on_event)
}

/// Notes in the HUD log the screens the planner measured, before and after
/// they changed (the first time, with none before): which screen, where,
/// how large, its scale and work area.
pub(super) fn displays_changed(before: &[HudMonitor], after: &[HudMonitor]) {
    let list = |monitors: &[HudMonitor]| {
        monitors
            .iter()
            .map(|monitor| {
                let (bounds, work) = (monitor.bounds, monitor.work_area);
                let name = monitor.runtime_id.trim_start_matches("monitor:");
                format!(
                    "{}{} {},{} {}x{} x{} work {},{} {}x{}",
                    hud_log::screen_name(name),
                    if monitor.primary { " primary" } else { "" },
                    bounds.x,
                    bounds.y,
                    bounds.width,
                    bounds.height,
                    monitor.scale_factor,
                    work.x,
                    work.y,
                    work.width,
                    work.height,
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let details = format!("before=[{}] after=[{}]", list(before), list(after));
    hud_log::record("displays", &details);
}

/// The window that had the keyboard before the HUD took it for typing.
pub(super) struct TextFocusOrigin(isize);

fn hwnd(window: &tauri::WebviewWindow) -> Result<windows::Win32::Foundation::HWND, String> {
    let raw = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    Ok(windows::Win32::Foundation::HWND(
        raw as *mut core::ffi::c_void,
    ))
}

/// Gives the HUD the keyboard for a text field. Windows lets a background
/// process take the foreground only while attached to the input of the
/// window in front, so the HUD joins that thread for the switch.
pub(super) fn begin_text_focus(
    window: &tauri::WebviewWindow,
) -> Result<Option<TextFocusOrigin>, String> {
    use windows::Win32::{
        System::Threading::{AttachThreadInput, GetCurrentThreadId},
        UI::{
            Input::KeyboardAndMouse::SetFocus,
            WindowsAndMessaging::{
                BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId,
                SetForegroundWindow,
            },
        },
    };
    let target = hwnd(window)?;
    unsafe {
        let previous = GetForegroundWindow();
        let origin = (!previous.is_invalid() && previous != target)
            .then_some(TextFocusOrigin(previous.0 as isize));
        let ours = GetCurrentThreadId();
        let theirs = if previous.is_invalid() {
            0
        } else {
            GetWindowThreadProcessId(previous, None)
        };
        let attached =
            theirs != 0 && theirs != ours && AttachThreadInput(ours, theirs, true).as_bool();
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);
        let _ = SetFocus(Some(target));
        if attached {
            let _ = AttachThreadInput(ours, theirs, false);
        }
        if GetForegroundWindow() != target {
            // The last resort Tauri offers.
            super::generic::begin_text_focus(window)?;
        }
        Ok(origin)
    }
}

/// Returns the keyboard to the window that had it, if it is still there.
pub(super) fn end_text_focus(
    window: &tauri::WebviewWindow,
    previous: Option<TextFocusOrigin>,
) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, IsWindow, SetForegroundWindow,
    };
    let Some(TextFocusOrigin(previous)) = previous else {
        return super::generic::end_text_focus(window, None);
    };
    let previous = windows::Win32::Foundation::HWND(previous as *mut core::ffi::c_void);
    unsafe {
        // Only while the HUD still holds the keyboard: a window the person
        // has since clicked into keeps it.
        if GetForegroundWindow() == hwnd(window)? && IsWindow(Some(previous)).as_bool() {
            let _ = SetForegroundWindow(previous);
        }
    }
    Ok(())
}

fn key_down(virtual_key: i32) -> bool {
    // Query only button/modifier state. The low "pressed since last call" bit is
    // deliberately ignored; no keyboard event stream is installed.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(virtual_key: i32) -> i16;
    }
    unsafe { GetAsyncKeyState(virtual_key) < 0 }
}

pub(super) fn left_mouse_down() -> Result<bool, String> {
    Ok(key_down(mouse_button_keys().0))
}

/// GetAsyncKeyState reports physical buttons; the HUD follows the user's
/// primary button just as the WebView's pointer events do.
fn mouse_button_keys() -> (i32, i32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    logical_mouse_buttons(unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0)
}

fn logical_mouse_buttons(swapped: bool) -> (i32, i32) {
    if swapped {
        (0x02, 0x01)
    } else {
        (0x01, 0x02)
    }
}

pub(super) fn pointer_keys() -> PointerKeys {
    let (primary, secondary) = mouse_button_keys();
    let buttons = [
        (primary, 1),
        (secondary, 2),
        (0x04, 4),
        (0x05, 8),
        (0x06, 16),
    ]
    .into_iter()
    .fold(0, |bits, (key, mask)| {
        bits | if key_down(key) { mask } else { 0 }
    });
    PointerKeys {
        buttons: Some(buttons),
        alt: Some(key_down(0x12)),
        ctrl: Some(key_down(0x11)),
        meta: Some(key_down(0x5b) || key_down(0x5c)),
        shift: Some(key_down(0x10)),
    }
}
