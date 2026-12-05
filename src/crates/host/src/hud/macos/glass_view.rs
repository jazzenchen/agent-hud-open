//! The system's glass views behind the HUD page, one per piece the page names
//! (the panel, the dock, its ends), each in the page's points measured from
//! the web view, which the window holds where its canvas is (canvas.rs).
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol};
use objc2::{msg_send, ClassType, MainThreadMarker};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView, NSWindow, NSWindowOrderingMode};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use objc2_web_kit::WKWebView;

use super::super::glass::GlassShape;

/// Looked up by name: the class does not exist before macOS 26, and a build
/// that linked it would not start there.
fn class() -> Option<&'static AnyClass> {
    AnyClass::get(c"NSGlassEffectView")
}

pub(super) fn available() -> bool {
    class().is_some()
}

/// The glass view's name, kept as its identifier.
fn named(view: &NSView, key: &str) -> bool {
    // SAFETY: -[NSView identifier] returns an NSString or nil.
    let identifier: Option<Retained<NSString>> = unsafe { msg_send![view, identifier] };
    identifier.is_some_and(|identifier| identifier.to_string() == key)
}

pub(super) fn lay(
    native: &NSWindow,
    key: &str,
    shape: Option<GlassShape>,
    dark: bool,
    clear: bool,
    _marker: MainThreadMarker,
) {
    let (Some(class), Some(content)) = (class(), native.contentView()) else {
        return;
    };
    let views = content.subviews();
    let laid = views
        .iter()
        .find(|view| view.isKindOfClass(class) && named(view, key));
    let Some(shape) = shape else {
        if let Some(glass) = laid {
            glass.removeFromSuperview();
        }
        return;
    };
    let Some(page) = views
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
    let frame = NSRect::new(
        NSPoint::new(held.origin.x + shape.x, y),
        NSSize::new(shape.width, shape.height),
    );
    let glass = laid.unwrap_or_else(|| {
        // SAFETY: NSGlassEffectView is an NSView; `new` returns one retained.
        let glass: Retained<NSView> = unsafe { msg_send![class, new] };
        glass.setAutoresizingMask(NSAutoresizingMaskOptions::empty());
        // SAFETY: -[NSView setIdentifier:] takes an NSString.
        unsafe {
            let _: () = msg_send![&*glass, setIdentifier: &*NSString::from_str(key)];
        }
        content.addSubview_positioned_relativeTo(&glass, NSWindowOrderingMode::Below, Some(&page));
        glass
    });
    glass.setFrame(frame);
    // SAFETY: -[NSGlassEffectView setCornerRadius:] takes a CGFloat, and
    // -setStyle: an NSGlassEffectViewStyle (NSInteger: 0 regular, 1 clear).
    // The screen's look says which (Clear glass in Settings): the regular one
    // is frosted, a milky white in the light look; the clear one lets the
    // desktop through in light and dark.
    unsafe {
        let _: () = msg_send![&*glass, setCornerRadius: shape.radius];
        let style: isize = if clear { 1 } else { 0 };
        let _: () = msg_send![&*glass, setStyle: style];
    }
    // The app never changes its own appearance (the HUD follows its screen's
    // look), so the glass is told which one the panel above it has.
    let name = NSString::from_str(if dark {
        "NSAppearanceNameDarkAqua"
    } else {
        "NSAppearanceNameAqua"
    });
    if let Some(appearances) = AnyClass::get(c"NSAppearance") {
        // SAFETY: +[NSAppearance appearanceNamed:] takes a name and returns an
        // appearance or nil; -[NSView setAppearance:] takes either.
        unsafe {
            let appearance: Option<Retained<AnyObject>> =
                msg_send![appearances, appearanceNamed: &*name];
            let _: () = msg_send![&*glass, setAppearance: appearance.as_deref()];
        }
    }
}

/// Moves every glass view by what the page just moved in the window (the
/// window grew or shrank round the canvas), so each stays behind its piece.
pub(super) fn follow_page(content: &NSView, dx: f64, dy: f64) {
    let Some(class) = class() else {
        return;
    };
    for view in content.subviews().iter() {
        if view.isKindOfClass(class) {
            let mut frame = view.frame();
            frame.origin.x += dx;
            frame.origin.y += dy;
            view.setFrame(frame);
        }
    }
}
