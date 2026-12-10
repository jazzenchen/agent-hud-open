//! A glass that moves with the HUD's tween instead of waiting for it to end.
//!
//! The page sends, once, where the piece starts and ends and the tween's
//! length and curve; AppKit then grows the glass's frame and fades it in in
//! the window server, on the same cubic Bézier the page's tween uses, so the
//! glass is there from the tween's first frame without a call per frame.
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{NSView, NSWindow, NSWindowOrderingMode};
use objc2_foundation::NSRect;
use objc2_quartz_core::CAMediaTimingFunction;

use super::views::dress;
use super::{class, glass_view, id, inside, keep, main_look, remove, Glass, Holder, LAID};

/// Marks the glass `key` of `parent` as moving for `tween`'s length.
fn moving(parent: &NSWindow, key: &str, tween: Tween) {
    let slot = (id(parent), key.to_owned());
    let until = std::time::Instant::now()
        + std::time::Duration::from_secs_f64(tween.seconds.max(0.) + 0.05);
    LAID.with(|laid| {
        if let Some(laid) = laid.borrow_mut().get_mut(&slot) {
            laid.moving_until = Some(until);
        }
    });
}

/// A tween: its length in seconds and its cubic Bézier's control points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tween {
    pub seconds: f64,
    pub ease: [f64; 4],
}

/// Grows the glass `key` of `parent` from `from` (screen points) to
/// `glass`'s frame over `tween`, fading it in, and keeps it shown there. A
/// glass already laid in the same style is reused; only its frame, corners
/// and alpha change. Only on the main thread.
pub(crate) fn grow(
    parent: &NSWindow,
    key: &str,
    from: NSRect,
    glass: Glass,
    tween: Tween,
    _marker: MainThreadMarker,
) {
    let Some(class) = class() else {
        return;
    };
    // SAFETY: borrowed, never owned (see the HUD glass trial).
    let content: *mut NSView = unsafe { msg_send![parent, contentView] };
    let Some(content) = (unsafe { content.as_ref() }) else {
        return;
    };
    let view = match reusable(parent, key, glass) {
        Some(view) => view,
        None => {
            remove(parent, key);
            main_look::hold(id(parent), true);
            let view = glass_view(class, glass);
            view.setAlphaValue(0.);
            content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
            view
        }
    };
    // Its look, in place: a glass already shown never goes for a frame.
    dress(&view, glass);
    view.setFrame(inside(parent, content, from));
    animate(tween, || {
        // SAFETY: an NSView's animator proxy takes the view's own setters.
        unsafe {
            let animator: *mut AnyObject = msg_send![&*view, animator];
            let _: () = msg_send![animator, setFrame: inside(parent, content, glass.frame)];
            let _: () = msg_send![animator, setAlphaValue: 1.0f64];
        }
    });
    keep(parent, key, Holder::View(view), glass, true);
    moving(parent, key, tween);
}

/// Shrinks the glass `key` of `parent` to `to` (screen points) and fades it
/// out over `tween`, kept for the next time. Only on the main thread.
pub(crate) fn fade_out(parent: &NSWindow, key: &str, to: NSRect, tween: Tween) {
    // SAFETY: borrowed, never owned (see the HUD glass trial).
    let content: *mut NSView = unsafe { msg_send![parent, contentView] };
    let Some(content) = (unsafe { content.as_ref() }) else {
        return;
    };
    let slot = (id(parent), key.to_owned());
    let view = LAID.with(|laid| {
        let mut laid = laid.borrow_mut();
        let laid = laid.get_mut(&slot)?;
        laid.shown = false;
        laid.glass.frame = to;
        match &laid.holder {
            Holder::View(view) => Some(view.clone()),
            Holder::Window(_) => None,
        }
    });
    let Some(view) = view else {
        return;
    };
    moving(parent, key, tween);
    animate(tween, || {
        // SAFETY: an NSView's animator proxy takes the view's own setters.
        unsafe {
            let animator: *mut AnyObject = msg_send![&*view, animator];
            let _: () = msg_send![animator, setFrame: inside(parent, content, to)];
            let _: () = msg_send![animator, setAlphaValue: 0.0f64];
        }
    });
}

/// The view of the glass `key`, wherever it lies and however it is drawn:
/// `grow` dresses it again.
fn reusable(parent: &NSWindow, key: &str, _glass: Glass) -> Option<objc2::rc::Retained<NSView>> {
    let slot = (id(parent), key.to_owned());
    LAID.with(|laid| match &laid.borrow().get(&slot)?.holder {
        Holder::View(view) => Some(view.clone()),
        Holder::Window(_) => None,
    })
}

/// Runs `changes` to an animator inside one NSAnimationContext group with
/// `tween`'s length and curve; at once where AppKit has no such context.
fn animate(tween: Tween, changes: impl FnOnce()) {
    let Some(context) = AnyClass::get(c"NSAnimationContext") else {
        changes();
        return;
    };
    let [x1, y1, x2, y2] = tween.ease.map(|value| value as f32);
    let curve = CAMediaTimingFunction::functionWithControlPoints(x1, y1, x2, y2);
    // SAFETY: NSAnimationContext's grouping wraps the animator's changes, as
    // AppKit documents; the duration is a CGFloat and the timing function a
    // CAMediaTimingFunction.
    unsafe {
        let _: () = msg_send![context, beginGrouping];
        let current: *mut AnyObject = msg_send![context, currentContext];
        let _: () = msg_send![current, setDuration: tween.seconds.max(0.)];
        let _: () = msg_send![current, setTimingFunction: &*curve];
        let _: () = msg_send![current, setAllowsImplicitAnimation: true];
        changes();
        let _: () = msg_send![context, endGrouping];
    }
}

/// Puts the glass `key` of `parent` where it was laid on the screen, once
/// done moving: the window may have grown or shrunk round the page while
/// AppKit grew it.
pub(super) fn place(parent: &NSWindow, key: &str) {
    // SAFETY: borrowed, never owned.
    let content: *mut NSView = unsafe { msg_send![parent, contentView] };
    let Some(content) = (unsafe { content.as_ref() }) else {
        return;
    };
    let slot = (id(parent), key.to_owned());
    LAID.with(|laid| {
        let mut laid = laid.borrow_mut();
        let Some(laid) = laid.get_mut(&slot) else {
            return;
        };
        if laid
            .moving_until
            .is_some_and(|until| std::time::Instant::now() < until)
        {
            return;
        }
        laid.moving_until = None;
        if let Holder::View(view) = &laid.holder {
            let frame = inside(parent, content, laid.glass.frame);
            if view.frame() != frame {
                view.setFrame(frame);
            }
        }
    });
}
