//! The system's glass under the HUD's pieces (the panel, the dock, its ends):
//! a glass view inside the HUD's window behind the page, made where the page
//! names it (glass_window.rs). The page measures each piece in its points from the web
//! view, which the window holds where its canvas is (canvas.rs).
use objc2::runtime::NSObjectProtocol;
use objc2::{msg_send, ClassType, MainThreadMarker};
use objc2_app_kit::{NSView, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_web_kit::WKWebView;

use super::super::glass::{GlassMotion, GlassShape};
use crate::glass_window::{self, Glass, Tween};

/// How the page asks for a glass to be drawn: light or dark, clear or
/// regular, shown or waiting hidden.
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    pub dark: bool,
    pub clear: bool,
    pub visible: bool,
}

pub(super) fn available() -> bool {
    glass_window::available()
}

pub(super) fn lay(
    native: &NSWindow,
    key: &str,
    shape: Option<GlassShape>,
    look: Look,
    motion: Option<GlassMotion>,
    marker: MainThreadMarker,
) {
    let Some(shape) = shape else {
        glass_window::remove(native, key);
        return;
    };
    let Some(frame) = on_screen(native, shape) else {
        return;
    };
    let glass = Glass {
        frame,
        radius: shape.radius,
        clear: look.clear,
        dark: look.dark,
    };
    if let Some(motion) = motion {
        let tween = Tween {
            seconds: motion.seconds,
            ease: motion.ease,
        };
        if !look.visible {
            glass_window::fade_out(native, key, frame, tween);
            return;
        }
        if let Some(from) = motion.from.and_then(|from| on_screen(native, from)) {
            glass_window::grow(native, key, from, glass, tween, marker);
            return;
        }
    }
    glass_window::lay_shown(native, key, glass, look.visible, marker);
}

/// A rectangle in the page's points, on the screen.
fn on_screen(native: &NSWindow, shape: GlassShape) -> Option<NSRect> {
    // SAFETY: borrowed, never owned (see the HUD glass trial).
    let content: *mut NSView = unsafe { msg_send![native, contentView] };
    let content = unsafe { content.as_ref() }?;
    let page = content
        .subviews()
        .iter()
        .find(|view| view.isKindOfClass(WKWebView::class()))?;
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
    Some(native.convertRectToScreen(content.convertRect_toView(inside, None)))
}

/// The window grew or shrank round its canvas and the page kept its place on
/// the screen: so does every glass under it.
pub(super) fn follow_page(native: &NSWindow) {
    glass_window::pin(native);
}
