//! A HUD out of sight comes back with a fade. Switching desktops, macOS slides
//! the window out with the old desktop and, once the new one is in, puts it
//! back at once, drawing it out of place for a frame on the way (the notch
//! halfway down the screen). The window is told when it is wholly out of
//! sight and when it is seen again (its occlusion state): out of sight it
//! turns clear, seen again it fades in, so the jump and the stray frame are
//! drawn clear. The same goes for a HUD hidden for a full-screen app and
//! shown again, or a screen that sleeps and wakes.
use block2::RcBlock;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{
    NSWindow, NSWindowDidChangeOcclusionStateNotification, NSWindowOcclusionState,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ptr::NonNull;

/// How long a HUD takes to fade back in, in seconds.
const FADE_IN: f64 = 0.25;

thread_local! {
    /// The HUD windows already watched, by window number (main thread only).
    static WATCHED: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
}

/// Watches a HUD window's occlusion, once for each window.
pub(super) fn watch(native: &NSWindow, _marker: MainThreadMarker) {
    let number = native.windowNumber();
    if !WATCHED.with(|watched| watched.borrow_mut().insert(number)) {
        return;
    }
    // The notification only comes while its window lives, and on the main
    // thread, so the window is read through it each time.
    let block = RcBlock::new(|note: NonNull<NSNotification>| {
        // SAFETY: the center passes a live notification for the call.
        let note = unsafe { note.as_ref() };
        let Some(object) = note.object() else {
            return;
        };
        let Ok(window) = object.downcast::<NSWindow>() else {
            return;
        };
        if window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible)
        {
            fade_in(&window);
        } else {
            window.setAlphaValue(0.0);
        }
    });
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: a block observer on the window's own notifications.
    let token = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidChangeOcclusionStateNotification),
            Some(native.as_ref()),
            None,
            &block,
        )
    };
    // Kept while the app runs: a screen's HUD window is reused, not rebuilt.
    std::mem::forget(token);
}

fn fade_in(window: &NSWindow) {
    if window.alphaValue() >= 1.0 {
        return;
    }
    let Some(context) = AnyClass::get(c"NSAnimationContext") else {
        window.setAlphaValue(1.0);
        return;
    };
    // SAFETY: NSAnimationContext's grouping wraps the window animator's
    // alpha, as AppKit documents; every value passed is a CGFloat.
    unsafe {
        let _: () = msg_send![context, beginGrouping];
        let current: *mut AnyObject = msg_send![context, currentContext];
        let _: () = msg_send![current, setDuration: FADE_IN];
        let animator: *mut AnyObject = msg_send![window, animator];
        let _: () = msg_send![animator, setAlphaValue: 1.0f64];
        let _: () = msg_send![context, endGrouping];
    }
}
