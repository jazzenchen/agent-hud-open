//! The system's glass under the HUD's pieces (the panel, the dock, its ends):
//! a glass window of its own under each, made where the page names it
//! (glass_window.rs). The page measures each piece in its points from the web
//! view, which the window holds where its canvas is (canvas.rs).
use objc2::runtime::NSObjectProtocol;
use objc2::{msg_send, ClassType, MainThreadMarker};
use objc2_app_kit::{NSView, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_web_kit::WKWebView;

use super::super::glass::GlassShape;
use crate::glass_window::{self, Glass};

pub(super) fn available() -> bool {
    glass_window::available()
}

pub(super) fn lay(
    native: &NSWindow,
    key: &str,
    shape: Option<GlassShape>,
    dark: bool,
    clear: bool,
    transparency: f64,
    marker: MainThreadMarker,
) {
    let Some(shape) = shape else {
        glass_window::remove(native, key);
        return;
    };
    // SAFETY: borrowed, never owned (see the HUD glass trial).
    let content: *mut NSView = unsafe { msg_send![native, contentView] };
    let Some(content) = (unsafe { content.as_ref() }) else {
        return;
    };
    let Some(page) = content
        .subviews()
        .iter()
        .find(|view| view.isKindOfClass(WKWebView::class()))
    else {
        return;
    };
    let held = page.frame();
    let y = if content.isFlipped() {
        held.origin.y + shape.y
    } else {
        held.origin.y + held.size.height - shape.y - shape.height
    };
    let inside = NSRect::new(
        NSPoint::new(held.origin.x + shape.x, y),
        NSSize::new(shape.width, shape.height),
    );
    let on_screen = native.convertRectToScreen(content.convertRect_toView(inside, None));
    glass_window::lay(
        native,
        key,
        Glass {
            frame: on_screen,
            radius: shape.radius,
            clear,
            dark,
            opacity: glass_window::opacity(transparency),
        },
        marker,
    );
}

/// The window grew or shrank round its canvas and the page kept its place on
/// the screen: so does every glass under it.
pub(super) fn follow_page(native: &NSWindow) {
    glass_window::pin(native);
}
