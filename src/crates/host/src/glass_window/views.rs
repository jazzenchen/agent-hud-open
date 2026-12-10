//! The glass's own views: a glass view drawn as asked, and (the glass lab's
//! comparison only) a borderless window of its own holding one.
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{
    NSBackingStoreType, NSView, NSWindow, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_foundation::NSString;

use super::Glass;

/// A new glass view, drawn as `glass` says.
pub(super) fn glass_view(class: &AnyClass, glass: Glass) -> Retained<NSView> {
    // SAFETY: NSGlassEffectView is an NSView; `new` returns one retained.
    let view: Retained<NSView> = unsafe { msg_send![class, new] };
    dress(&view, glass);
    // SAFETY: an NSView answers -setAccessibilityElement:.
    // Nothing to read or press: kept out of the accessibility tree.
    unsafe {
        let _: () = msg_send![&*view, setAccessibilityElement: false];
    }
    view
}

/// Draws the glass view `view` as `glass` says: its style, corners and
/// appearance. A glass already laid is dressed again in place when its look
/// changes, rather than made anew, so it never goes for a frame.
pub(super) fn dress(view: &NSView, glass: Glass) {
    // SAFETY: NSGlassEffectView answers -setStyle:, -setCornerRadius: and
    // -setAppearance: with an NSInteger, a CGFloat and an appearance or nil.
    unsafe {
        let style: isize = if glass.clear { 1 } else { 0 };
        let _: () = msg_send![view, setStyle: style];
        let _: () = msg_send![view, setCornerRadius: glass.radius];
        // The app never changes its own appearance (each window follows its
        // screen's look), so the glass is told the one the page above has.
        if let Some(appearances) = AnyClass::get(c"NSAppearance") {
            let name = NSString::from_str(if glass.dark {
                "NSAppearanceNameDarkAqua"
            } else {
                "NSAppearanceNameAqua"
            });
            let appearance: *mut AnyObject = msg_send![appearances, appearanceNamed: &*name];
            let _: () = msg_send![view, setAppearance: appearance];
        }
    }
}

pub(super) fn own_window(
    parent: &NSWindow,
    class: &AnyClass,
    glass: Glass,
    marker: MainThreadMarker,
) -> Retained<NSWindow> {
    // SAFETY: a plain borderless window on the main thread, kept in LAID
    // (released when closed is off) until it is taken away.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            marker.alloc::<NSWindow>(),
            glass.frame,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setOpaque(false);
    window.setHasShadow(false);
    window.setIgnoresMouseEvents(true);
    window.setLevel(parent.level());
    window.setCollectionBehavior(parent.collectionBehavior());
    // SAFETY: +[NSColor clearColor] returns a colour; NSWindow answers
    // -setBackgroundColor: and -setAccessibilityElement:.
    unsafe {
        let colors = AnyClass::get(c"NSColor").expect("NSColor");
        let clear: *mut AnyObject = msg_send![colors, clearColor];
        let _: () = msg_send![&*window, setBackgroundColor: clear];
        let _: () = msg_send![&*window, setAccessibilityElement: false];
    }
    window.setContentView(Some(&glass_view(class, glass)));
    // SAFETY: both windows are alive on the main thread; the child is
    // taken off again (removeChildWindow) before it is closed.
    unsafe { parent.addChildWindow_ordered(&window, NSWindowOrderingMode::Below) };
    window
}
