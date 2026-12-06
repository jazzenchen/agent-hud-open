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

/// How many glass views wait, hidden, for the pieces that will ask for one
/// (the panel, the dock, its two ends).
const SPARES: usize = 4;
/// The name a waiting glass view carries until a piece takes it.
const SPARE: &str = "spare";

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
    // SAFETY: borrowed, never owned (see the HUD glass trial).
    let content: *mut NSView = unsafe { msg_send![native, contentView] };
    let (Some(class), Some(content)) = (class(), unsafe { content.as_ref() }) else {
        return;
    };
    let views = content.subviews();
    let laid = views
        .iter()
        .find(|view| view.isKindOfClass(class) && named(view, key));
    let Some(shape) = shape else {
        // Hidden, not taken away: a glass view added again later, to a
        // window already on screen, would draw no blur.
        if let Some(glass) = laid {
            glass.setHidden(true);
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
    let spare = || {
        views
            .iter()
            .find(|view| view.isKindOfClass(class) && named(view, SPARE))
    };
    let glass = laid
        .or_else(spare)
        .unwrap_or_else(|| make(content, &page, class));
    // SAFETY: -[NSView setIdentifier:] takes an NSString.
    unsafe {
        let _: () = msg_send![&*glass, setIdentifier: &*NSString::from_str(key)];
    }
    glass.setHidden(false);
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

/// A glass view, hidden and waiting, just behind the page.
fn make(content: &NSView, page: &NSView, class: &AnyClass) -> Retained<NSView> {
    // SAFETY: NSGlassEffectView is an NSView; `new` returns one retained.
    let glass: Retained<NSView> = unsafe { msg_send![class, new] };
    glass.setAutoresizingMask(NSAutoresizingMaskOptions::empty());
    glass.setHidden(true);
    // SAFETY: -[NSView setIdentifier:] takes an NSString.
    unsafe {
        let _: () = msg_send![&*glass, setIdentifier: &*NSString::from_str(SPARE)];
    }
    content.addSubview_positioned_relativeTo(&glass, NSWindowOrderingMode::Below, Some(page));
    glass
}

/// Lays the glass views a HUD window's pieces will take, hidden, before the
/// window first shows. Only on the main thread.
pub(super) fn prepare(native: &NSWindow, _marker: MainThreadMarker) {
    // SAFETY: borrowed, never owned (see the HUD glass trial).
    let content: *mut NSView = unsafe { msg_send![native, contentView] };
    let (Some(class), Some(content)) = (class(), unsafe { content.as_ref() }) else {
        return;
    };
    let views = content.subviews();
    let laid = views
        .iter()
        .filter(|view| view.isKindOfClass(class))
        .count();
    let Some(page) = views
        .iter()
        .find(|view| view.isKindOfClass(WKWebView::class()))
    else {
        return;
    };
    for _ in laid..SPARES {
        make(content, &page, class);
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
