//! Liquid Glass in windows of its own (macOS 26 and later), under Statistics
//! and under the HUD's pieces.
//!
//! On the owner's screen (12-07), glass inside one of our web windows drew
//! its blur only when it was made with the window and never touched again:
//! glass added later, shown later, resized later, or laid under the lab's
//! whole page drew none, while every plain AppKit window made with its
//! glass did. So each glass here is a borderless window of its own, made
//! with its glass at its final place and size, a child of the window it lies
//! under so it moves with it, letting every click through. When the shape
//! changes it is not changed: it is closed and a new one made.
use std::cell::RefCell;
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{
    NSBackingStoreType, NSView, NSWindow, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_foundation::{NSRect, NSString};

/// How a glass is drawn: what makes a new window when it differs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glass {
    /// In screen points, AppKit's (from the bottom left).
    pub frame: NSRect,
    pub radius: f64,
    /// The clear glass rather than the regular one.
    pub clear: bool,
    pub dark: bool,
    /// How much of the glass is drawn, 0 to 1 (see `opacity`).
    pub opacity: f64,
}

struct Laid {
    window: Retained<NSWindow>,
    glass: Glass,
}

thread_local! {
    /// The glass windows laid, by the window they lie under and the piece's
    /// name. Only the main thread, which owns them, touches it.
    static LAID: RefCell<HashMap<(usize, String), Laid>> = RefCell::new(HashMap::new());
}

/// Looked up by name: the class does not exist before macOS 26, and a build
/// that linked it would not start there.
fn class() -> Option<&'static AnyClass> {
    AnyClass::get(c"NSGlassEffectView")
}

pub(crate) fn available() -> bool {
    class().is_some()
}

/// How much of the glass a look's transparency draws. The system's glass
/// blurs what is behind it heavily; drawn partly, it mixes that blur with
/// the sharp desktop. So the transparency slider's last stretch thins the
/// glass: whole up to 80%, then less, to a faint pane at 100% that leaves
/// the desktop almost sharp, with the glass's tint and rim.
pub(crate) fn opacity(transparency: f64) -> f64 {
    const FROM: f64 = 0.8;
    const FAINTEST: f64 = 0.3;
    let past = ((transparency - FROM) / (1. - FROM)).clamp(0., 1.);
    1. - past * (1. - FAINTEST)
}

fn id(parent: &NSWindow) -> usize {
    parent as *const NSWindow as usize
}

/// Lays the glass `key` under `parent`, or keeps the one there when it is
/// drawn the same. Only on the main thread.
pub(crate) fn lay(parent: &NSWindow, key: &str, glass: Glass, marker: MainThreadMarker) {
    let Some(class) = class() else {
        return;
    };
    let slot = (id(parent), key.to_owned());
    if LAID.with(|laid| {
        laid.borrow()
            .get(&slot)
            .is_some_and(|laid| laid.glass == glass)
    }) {
        return;
    }
    remove(parent, key);
    let window = make(parent, class, glass, marker);
    LAID.with(|laid| laid.borrow_mut().insert(slot, Laid { window, glass }));
}

/// Takes the glass `key` from under `parent`. Only on the main thread.
pub(crate) fn remove(parent: &NSWindow, key: &str) {
    let slot = (id(parent), key.to_owned());
    if let Some(laid) = LAID.with(|laid| laid.borrow_mut().remove(&slot)) {
        close(parent, &laid.window);
    }
}

/// Takes the glass from under windows that are no longer on screen (a closed
/// Statistics window). Only on the main thread.
pub(crate) fn prune(marker: MainThreadMarker) {
    let application = objc2_app_kit::NSApplication::sharedApplication(marker);
    let live: Vec<usize> = application
        .windows()
        .iter()
        .filter(|window| window.isVisible())
        .map(|window| &*window as *const NSWindow as usize)
        .collect();
    let gone: Vec<Laid> = LAID.with(|laid| {
        let mut laid = laid.borrow_mut();
        let keys: Vec<_> = laid
            .keys()
            .filter(|(owner, _)| !live.contains(owner))
            .cloned()
            .collect();
        keys.into_iter()
            .filter_map(|key| laid.remove(&key))
            .collect()
    });
    // Each is taken off its window first, as `close` does: a parent left
    // holding a closed child breaks what accessibility clients read of the
    // app's windows.
    for laid in gone {
        if let Some(parent) = laid.window.parentWindow() {
            parent.removeChildWindow(&laid.window);
        }
        laid.window.orderOut(None);
        laid.window.close();
    }
}

/// Puts every glass under `parent` back where it was laid on the screen: the
/// page kept its place while the window grew or shrank round it, and AppKit
/// may have moved the window's children with it. Moving a glass window
/// keeps its blur.
pub(crate) fn pin(parent: &NSWindow) {
    let owner = id(parent);
    LAID.with(|laid| {
        for ((o, _), laid) in laid.borrow().iter() {
            if *o == owner && laid.window.frame().origin != laid.glass.frame.origin {
                laid.window.setFrameOrigin(laid.glass.frame.origin);
            }
        }
    });
}

fn close(parent: &NSWindow, window: &NSWindow) {
    parent.removeChildWindow(window);
    window.orderOut(None);
    window.close();
}

fn make(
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
    // Nothing to read or press: kept out of the accessibility tree, so
    // VoiceOver and other clients reach the app's own windows.
    // SAFETY: NSWindow and NSView answer -setAccessibilityElement:, a BOOL.
    unsafe {
        let _: () = msg_send![&*window, setAccessibilityElement: false];
    }
    // SAFETY: +[NSColor clearColor] returns a colour; -setBackgroundColor:
    // takes one. NSGlassEffectView is an NSView; `new` returns one retained,
    // and -setStyle:, -setCornerRadius:, -setAppearance: take an
    // NSInteger, a CGFloat and an appearance or nil.
    unsafe {
        let colors = AnyClass::get(c"NSColor").expect("NSColor");
        let clear: *mut AnyObject = msg_send![colors, clearColor];
        let _: () = msg_send![&*window, setBackgroundColor: clear];
        let view: Retained<NSView> = msg_send![class, new];
        let style: isize = if glass.clear { 1 } else { 0 };
        let _: () = msg_send![&*view, setStyle: style];
        let _: () = msg_send![&*view, setCornerRadius: glass.radius];
        // The app never changes its own appearance (each window follows its
        // screen's look), so the glass is told the one the page above has.
        if let Some(appearances) = AnyClass::get(c"NSAppearance") {
            let name = NSString::from_str(if glass.dark {
                "NSAppearanceNameDarkAqua"
            } else {
                "NSAppearanceNameAqua"
            });
            let appearance: *mut AnyObject = msg_send![appearances, appearanceNamed: &*name];
            let _: () = msg_send![&*view, setAppearance: appearance];
        }
        let _: () = msg_send![&*view, setAccessibilityElement: false];
        view.setAlphaValue(glass.opacity);
        window.setContentView(Some(&view));
    }
    // SAFETY: both windows are alive on the main thread; the child is
    // taken off again (removeChildWindow) before it is closed.
    unsafe { parent.addChildWindow_ordered(&window, NSWindowOrderingMode::Below) };
    window
}

/// Lays the glass `key` again at `frame` when it lies elsewhere, drawn as
/// before. Only on the main thread.
pub(crate) fn refit(parent: &NSWindow, key: &str, frame: NSRect, marker: MainThreadMarker) {
    let slot = (id(parent), key.to_owned());
    let Some(glass) = LAID.with(|laid| laid.borrow().get(&slot).map(|laid| laid.glass)) else {
        return;
    };
    if glass.frame != frame {
        lay(parent, key, Glass { frame, ..glass }, marker);
    }
}

#[cfg(test)]
#[path = "glass_window/tests.rs"]
mod tests;
