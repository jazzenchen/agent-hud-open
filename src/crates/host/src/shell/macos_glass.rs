//! Liquid Glass under a window's page (macOS 26 and later): the system's
//! glass view at the back of the window. The page lays its ground's colour
//! over it, as solid as the look's transparency leaves it, so ink and cards
//! read the same over any desktop.
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol};
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView, NSWindow, NSWindowOrderingMode};
use objc2_foundation::NSString;

/// Looked up by name: the class does not exist before macOS 26, and a build
/// that linked it would not start there.
fn class() -> Option<&'static AnyClass> {
    AnyClass::get(c"NSGlassEffectView")
}

pub(super) fn available() -> bool {
    class().is_some()
}

/// Lays the glass behind the window's page, in the look's light or dark, or
/// takes it away. Only on the main thread.
pub(super) fn set(native: &NSWindow, on: bool, dark: bool, clear: bool, _marker: MainThreadMarker) {
    let (Some(class), Some(content)) = (class(), native.contentView()) else {
        return;
    };
    let laid = content
        .subviews()
        .iter()
        .find(|view| view.isKindOfClass(class));
    if !on {
        if let Some(glass) = laid {
            glass.removeFromSuperview();
        }
        return;
    }
    let glass = laid.unwrap_or_else(|| {
        // SAFETY: NSGlassEffectView is an NSView; `new` returns one retained.
        let glass: Retained<NSView> = unsafe { msg_send![class, new] };
        glass.setFrame(content.bounds());
        glass.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content.addSubview_positioned_relativeTo(&glass, NSWindowOrderingMode::Below, None);
        glass
    });
    // Frosted, or clear where the screen's look asks for it (Clear glass).
    // SAFETY: -setStyle: takes an NSGlassEffectViewStyle (NSInteger).
    unsafe {
        let style: isize = if clear { 1 } else { 0 };
        let _: () = msg_send![&*glass, setStyle: style];
    }
    // The app never changes its own appearance (windows follow their
    // screens), so the glass is told which one the page above it has.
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
