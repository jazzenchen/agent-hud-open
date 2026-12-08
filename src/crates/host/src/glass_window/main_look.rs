//! Liquid Glass draws its clear, lensing look only in a window that has the
//! main (or key) appearance; elsewhere it falls back to a heavy, even blur
//! that reads as the old frosted material. The HUD's panel never becomes
//! main, and Statistics stops being main the moment another app is in front.
//! Measured 12-09 on macOS 26.6: a panel of an inactive app whose
//! -hasMainAppearance answered YES drew the same glass as the focused
//! window; -isMainWindow, -isKeyWindow, _setForceMainAppearance: and the
//! glass's _subduedState changed nothing.
//!
//! So NSWindow's -hasMainAppearance is answered YES for the windows that hold
//! glass, and as before for every other window.
use std::collections::HashSet;
use std::sync::{Mutex, Once, OnceLock};

use objc2::ffi::{class_getInstanceMethod, method_setImplementation};
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::sel;

/// The windows that hold glass, by address.
static HELD: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
/// NSWindow's own -hasMainAppearance.
static ORIGINAL: OnceLock<Imp> = OnceLock::new();
static INSTALL: Once = Once::new();

type Answer = unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool;

unsafe extern "C-unwind" fn has_main_appearance(this: *mut AnyObject, selector: Sel) -> Bool {
    let held = HELD
        .lock()
        .map(|held| {
            held.as_ref()
                .is_some_and(|held| held.contains(&(this as usize)))
        })
        .unwrap_or(false);
    if held {
        return Bool::YES;
    }
    match ORIGINAL.get() {
        // SAFETY: the original implementation of the same selector.
        Some(original) => unsafe { std::mem::transmute::<Imp, Answer>(*original)(this, selector) },
        None => Bool::NO,
    }
}

fn install() {
    INSTALL.call_once(|| {
        let Some(class) = AnyClass::get(c"NSWindow") else {
            return;
        };
        // SAFETY: NSWindow has -hasMainAppearance (a BOOL getter); the new
        // implementation has the same signature and calls the original.
        unsafe {
            let method = class_getInstanceMethod(class, sel!(hasMainAppearance));
            if method.is_null() {
                return;
            }
            let new = std::mem::transmute::<Answer, Imp>(has_main_appearance);
            if let Some(original) = method_setImplementation(method, new) {
                let _ = ORIGINAL.set(original);
            }
        }
    });
}

/// The window at `window` holds glass, or no longer does.
pub(super) fn hold(window: usize, held: bool) {
    install();
    if let Ok(mut set) = HELD.lock() {
        let set = set.get_or_insert_with(HashSet::new);
        if held {
            set.insert(window);
        } else {
            set.remove(&window);
        }
    }
}
