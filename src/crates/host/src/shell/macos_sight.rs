//! Whether Settings or Statistics is in sight. AppKit counts a window on
//! another desktop as visible, so only its occlusion state says whether it
//! can be seen: on another desktop, minimized, behind a full-screen app or
//! wholly covered, it cannot. Each change is kept here and its window's
//! activity told again, so a page out of sight asks for nothing and is sent
//! nothing until it is seen again.
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSWindow, NSWindowCollectionBehavior, NSWindowDidChangeOcclusionStateNotification,
    NSWindowOcclusionState,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::NonNull;
use std::sync::{Mutex, PoisonError};
use tauri::Manager;

type Observer = Retained<ProtocolObject<dyn NSObjectProtocol>>;

/// Whether each window label is in sight, as its occlusion state last said.
static SIGHT: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

thread_local! {
    /// The window number each label is watched by, and its observer (main
    /// thread only). Settings and Statistics are built again after a close,
    /// so a label's new window takes the old one's place.
    static WATCHED: RefCell<HashMap<String, (isize, Observer)>> = RefCell::new(HashMap::new());
}

pub(super) fn seen(label: &str) -> bool {
    let sight = SIGHT.lock().unwrap_or_else(PoisonError::into_inner);
    sight
        .as_ref()
        .and_then(|sight| sight.get(label).copied())
        .unwrap_or(true)
}

fn set(label: &str, seen: Option<bool>) {
    let mut sight = SIGHT.lock().unwrap_or_else(PoisonError::into_inner);
    let sight = sight.get_or_insert_with(HashMap::new);
    match seen {
        Some(seen) => sight.insert(label.to_owned(), seen),
        None => sight.remove(label),
    };
}

/// Watches a window's occlusion, once for each window it is built as.
pub(super) fn watch(window: &tauri::WebviewWindow, native: &NSWindow) {
    let number = native.windowNumber();
    let label = window.label().to_owned();
    let known = WATCHED.with(|watched| {
        watched
            .borrow()
            .get(&label)
            .is_some_and(|(watched, _)| *watched == number)
    });
    if known {
        return;
    }
    // A window built again starts as seen, whatever its last one was.
    set(&label, None);
    let app = window.app_handle().clone();
    let named = label.clone();
    // The notification comes on the main thread while its window lives; the
    // window is read through it each time.
    let block = RcBlock::new(move |note: NonNull<NSNotification>| {
        // SAFETY: the center passes a live notification for the call.
        let note = unsafe { note.as_ref() };
        let Some(object) = note.object() else {
            return;
        };
        let Ok(window) = object.downcast::<NSWindow>() else {
            return;
        };
        let seen = window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible);
        // A permanent MoveToActiveSpace lets another app come in front
        // when returning from full screen. Restore normal ordering without
        // activating the app or raising the window.
        let moving = NSWindowCollectionBehavior::MoveToActiveSpace;
        if seen && window.isOnActiveSpace() && window.collectionBehavior().contains(moving) {
            window.setCollectionBehavior(window.collectionBehavior() - moving);
        }
        set(&named, Some(seen));
        crate::activity::notify(&app, &named);
    });
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: a block observer on the window's own notifications.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidChangeOcclusionStateNotification),
            Some(native.as_ref()),
            None,
            &block,
        )
    };
    let replaced = WATCHED.with(|watched| watched.borrow_mut().insert(label, (number, observer)));
    if let Some((_, old)) = replaced {
        // SAFETY: the observer this center returned for the closed window.
        unsafe { center.removeObserver(old.as_ref()) };
    }
}
