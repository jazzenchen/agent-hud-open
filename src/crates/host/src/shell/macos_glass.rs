//! Liquid Glass under a window's page (macOS 26 and later): a glass window of
//! its own just under it (glass_window.rs). The page lays its ground's colour
//! over it, as solid as the look's transparency leaves it, so ink and cards
//! read the same over any desktop.
use objc2::runtime::Sel;
use objc2::{msg_send, sel, MainThreadMarker};
use objc2_app_kit::NSWindow;

use crate::glass_window::{self, Glass};

/// The one glass a window has: its whole frame.
const KEY: &str = "window";

pub(super) fn available() -> bool {
    glass_window::available()
}

/// The window's own corner radius, where AppKit says it; else the one a
/// titled window has on macOS 26.
fn corner(native: &NSWindow) -> f64 {
    let asked: Sel = sel!(_cornerRadius);
    // SAFETY: -respondsToSelector: takes a selector; -_cornerRadius, where
    // there, returns a CGFloat.
    unsafe {
        let has: bool = msg_send![native, respondsToSelector: asked];
        if has {
            let radius: f64 = msg_send![native, _cornerRadius];
            if radius.is_finite() && radius > 0. {
                return radius;
            }
        }
    }
    16.
}

/// Lays the glass under the window, in the look's light or dark, clear or
/// regular, or takes it away. Only on the main thread.
pub(super) fn set(
    native: &NSWindow,
    on: bool,
    dark: bool,
    clear: bool,
    transparency: f64,
    marker: MainThreadMarker,
) {
    if !on {
        glass_window::remove(native, KEY);
        return;
    }
    glass_window::lay(
        native,
        KEY,
        Glass {
            frame: native.frame(),
            radius: corner(native),
            clear,
            dark,
            opacity: glass_window::opacity(transparency),
        },
        marker,
    );
}

/// After the window's size has settled: a glass of the new size, where the
/// window has one. Only on the main thread.
pub(super) fn refit(native: &NSWindow, marker: MainThreadMarker) {
    glass_window::refit(native, KEY, native.frame(), marker);
}

/// Takes the glass from under windows no longer on screen.
pub(super) fn prune(marker: MainThreadMarker) {
    glass_window::prune(marker);
}
