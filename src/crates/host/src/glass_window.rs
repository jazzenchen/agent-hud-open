//! Liquid Glass (macOS 26 and later) under Statistics and under the HUD's
//! pieces.
//!
//! Each glass is a view inside the window it lies under, behind the web
//! page, as the glass lab lays it "inside the window". On the owner's
//! screen (12-09) that glass reads as Liquid Glass in both styles, while a
//! glass in a borderless window of its own under the page (how 12-07 laid
//! it) drew a heavy, even blur that looked like the old frosted material.
//! The lab can still lay that one, to compare (`lay_own_window`).
//!
//! The window holding a glass answers that it looks main (main_look.rs):
//! without that, the glass in a window not in front (the HUD's panel always)
//! falls back to that same heavy blur.
//!
//! A glass is never changed once laid: when its shape or style changes it is
//! taken away and a new one made.
use std::cell::RefCell;
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{
    NSBackingStoreType, NSView, NSWindow, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_foundation::{NSRect, NSString};

#[path = "glass_window/main_look.rs"]
mod main_look;

/// How a glass is drawn: what makes a new one when it differs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glass {
    /// In screen points, AppKit's (from the bottom left).
    pub frame: NSRect,
    pub radius: f64,
    /// The clear glass rather than the regular one.
    pub clear: bool,
    pub dark: bool,
}

/// What holds a laid glass: a view inside its window, or (the lab's
/// comparison only) a borderless window of its own under it.
enum Holder {
    View(Retained<NSView>),
    Window(Retained<NSWindow>),
}

struct Laid {
    holder: Holder,
    glass: Glass,
}

thread_local! {
    /// The glass laid, by the window it lies under and the piece's name.
    /// Only the main thread, which owns them, touches it.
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

fn id(parent: &NSWindow) -> usize {
    parent as *const NSWindow as usize
}

/// Lays the glass `key` inside `parent`, behind its page, or keeps the one
/// there when it is drawn the same. Only on the main thread.
pub(crate) fn lay(parent: &NSWindow, key: &str, glass: Glass, _marker: MainThreadMarker) {
    let Some(class) = class() else {
        return;
    };
    if same(parent, key, glass, false) {
        return;
    }
    remove(parent, key);
    // SAFETY: borrowed, never owned (see the HUD glass trial).
    let content: *mut NSView = unsafe { msg_send![parent, contentView] };
    let Some(content) = (unsafe { content.as_ref() }) else {
        return;
    };
    // The window answers that it looks main, so the glass draws clear
    // whether or not it is in front (main_look.rs).
    main_look::hold(id(parent), true);
    let view = glass_view(class, glass);
    view.setFrame(inside(parent, content, glass.frame));
    // Below every other view of the content: behind the web page.
    content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
    keep(parent, key, Holder::View(view), glass);
}

/// The glass lab's comparison: the glass `key` in a borderless window of its
/// own under `parent`, as 12-07 laid it. Only on the main thread.
pub(crate) fn lay_own_window(parent: &NSWindow, key: &str, glass: Glass, marker: MainThreadMarker) {
    let Some(class) = class() else {
        return;
    };
    if same(parent, key, glass, true) {
        return;
    }
    remove(parent, key);
    let window = own_window(parent, class, glass, marker);
    keep(parent, key, Holder::Window(window), glass);
}

fn same(parent: &NSWindow, key: &str, glass: Glass, own_window: bool) -> bool {
    let slot = (id(parent), key.to_owned());
    LAID.with(|laid| {
        laid.borrow().get(&slot).is_some_and(|laid| {
            laid.glass == glass && matches!(laid.holder, Holder::Window(_)) == own_window
        })
    })
}

fn keep(parent: &NSWindow, key: &str, holder: Holder, glass: Glass) {
    let slot = (id(parent), key.to_owned());
    LAID.with(|laid| laid.borrow_mut().insert(slot, Laid { holder, glass }));
}

/// Takes the glass `key` from `parent`. Only on the main thread.
pub(crate) fn remove(parent: &NSWindow, key: &str) {
    let slot = (id(parent), key.to_owned());
    if let Some(laid) = LAID.with(|laid| laid.borrow_mut().remove(&slot)) {
        take_away(laid.holder);
    }
    release_if_bare(id(parent));
}

/// The window looks main again only when it is: once it holds no glass.
fn release_if_bare(owner: usize) {
    let bare = LAID.with(|laid| laid.borrow().keys().all(|(o, _)| *o != owner));
    if bare {
        main_look::hold(owner, false);
    }
}

/// Forgets the glass of windows that are no longer on screen (a closed
/// Statistics window). Only on the main thread.
pub(crate) fn prune(marker: MainThreadMarker) {
    let application = objc2_app_kit::NSApplication::sharedApplication(marker);
    let live: Vec<usize> = application
        .windows()
        .iter()
        .filter(|window| window.isVisible())
        .map(|window| &*window as *const NSWindow as usize)
        .collect();
    let gone: Vec<(usize, Laid)> = LAID.with(|laid| {
        let mut laid = laid.borrow_mut();
        let keys: Vec<_> = laid
            .keys()
            .filter(|(owner, _)| !live.contains(owner))
            .cloned()
            .collect();
        keys.into_iter()
            .filter_map(|key| laid.remove(&key).map(|laid| (key.0, laid)))
            .collect()
    });
    for (owner, laid) in gone {
        take_away(laid.holder);
        release_if_bare(owner);
    }
}

/// Puts every glass of `parent` back where it was laid on the screen: the
/// page kept its place while the window grew or shrank round it.
pub(crate) fn pin(parent: &NSWindow) {
    let owner = id(parent);
    // SAFETY: borrowed, never owned.
    let content: *mut NSView = unsafe { msg_send![parent, contentView] };
    let content = unsafe { content.as_ref() };
    LAID.with(|laid| {
        for ((o, _), laid) in laid.borrow().iter() {
            if *o != owner {
                continue;
            }
            match (&laid.holder, content) {
                (Holder::View(view), Some(content)) => {
                    let frame = inside(parent, content, laid.glass.frame);
                    if view.frame() != frame {
                        view.setFrame(frame);
                    }
                }
                (Holder::Window(window), _) if window.frame().origin != laid.glass.frame.origin => {
                    window.setFrameOrigin(laid.glass.frame.origin);
                }
                _ => {}
            }
        }
    });
}

/// Lays the glass `key` again at `frame` when it lies elsewhere, drawn as
/// before. Only on the main thread.
pub(crate) fn refit(parent: &NSWindow, key: &str, frame: NSRect, marker: MainThreadMarker) {
    let slot = (id(parent), key.to_owned());
    let Some((glass, own_window)) = LAID.with(|laid| {
        laid.borrow()
            .get(&slot)
            .map(|laid| (laid.glass, matches!(laid.holder, Holder::Window(_))))
    }) else {
        return;
    };
    if glass.frame == frame {
        return;
    }
    let glass = Glass { frame, ..glass };
    if own_window {
        lay_own_window(parent, key, glass, marker);
    } else {
        lay(parent, key, glass, marker);
    }
}

/// A screen rectangle in `content`'s own points.
fn inside(parent: &NSWindow, content: &NSView, screen: NSRect) -> NSRect {
    content.convertRect_fromView(parent.convertRectFromScreen(screen), None)
}

fn take_away(holder: Holder) {
    match holder {
        Holder::View(view) => view.removeFromSuperview(),
        Holder::Window(window) => {
            // Taken off its window first: a parent left holding a closed
            // child breaks what accessibility clients read of the app.
            if let Some(parent) = window.parentWindow() {
                parent.removeChildWindow(&window);
            }
            window.orderOut(None);
            window.close();
        }
    }
}

/// A new glass view, drawn as `glass` says.
fn glass_view(class: &AnyClass, glass: Glass) -> Retained<NSView> {
    // SAFETY: NSGlassEffectView is an NSView; `new` returns one retained,
    // and -setStyle:, -setCornerRadius:, -setAppearance: take an
    // NSInteger, a CGFloat and an appearance or nil.
    unsafe {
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
        // Nothing to read or press: kept out of the accessibility tree.
        let _: () = msg_send![&*view, setAccessibilityElement: false];
        view
    }
}

fn own_window(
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
