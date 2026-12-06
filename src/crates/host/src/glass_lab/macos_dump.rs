//! The view trees of the app's windows: what is laid where, and the layers
//! under each view, for the glass lab's log.
use std::fmt::Write as _;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSArray, NSRect, NSString};

/// Every window of the app. Only on the main thread.
pub(super) fn all_windows() -> String {
    let mut out = String::new();
    // SAFETY: plain getters on the main thread, all borrowed.
    unsafe {
        let workspace: *mut AnyObject =
            msg_send![AnyClass::get(c"NSWorkspace").unwrap(), sharedWorkspace];
        let reduce: bool = msg_send![workspace, accessibilityDisplayShouldReduceTransparency];
        let increase: bool = msg_send![workspace, accessibilityDisplayShouldIncreaseContrast];
        let _ = writeln!(
            out,
            "reduce transparency {reduce}, increase contrast {increase}"
        );
        let application: *mut AnyObject =
            msg_send![AnyClass::get(c"NSApplication").unwrap(), sharedApplication];
        let policy: isize = msg_send![application, activationPolicy];
        let appearance: *mut AnyObject = msg_send![application, effectiveAppearance];
        let name: *mut NSString = msg_send![appearance, name];
        let _ = writeln!(
            out,
            "activation policy {policy}, app appearance {}",
            (*name)
        );
        let windows: *mut NSArray<AnyObject> = msg_send![application, windows];
        for window in (*windows).iter() {
            one(&mut out, &window);
        }
    }
    out
}

/// One window, its view tree from the frame view down. Only on the main
/// thread.
pub(super) fn window(window: &AnyObject) -> String {
    let mut out = String::new();
    // SAFETY: plain getters on the main thread, all borrowed.
    unsafe { one(&mut out, window) };
    out
}

unsafe fn one(out: &mut String, window: &AnyObject) {
    {
        {
            let title: *mut NSString = msg_send![window, title];
            let opaque: bool = msg_send![window, isOpaque];
            let visible: bool = msg_send![window, isVisible];
            let level: isize = msg_send![window, level];
            let sharing: usize = msg_send![window, sharingType];
            let mask: usize = msg_send![window, styleMask];
            let clear_bar: bool = msg_send![window, titlebarAppearsTransparent];
            let background: *mut AnyObject = msg_send![window, backgroundColor];
            let background: *mut NSString = msg_send![background, description];
            let alpha: f64 = msg_send![window, alphaValue];
            let has_shadow: bool = msg_send![window, hasShadow];
            let _ = writeln!(
                out,
                "\nwindow {} {:?} opaque {opaque} visible {visible} level {level} sharing {sharing} mask {mask:#x} clearBar {clear_bar} alpha {alpha:.2} shadow {has_shadow} background {}",
                window.class().name().to_string_lossy(),
                (*title).to_string(),
                (*background),
            );
            let content: *mut AnyObject = msg_send![window, contentView];
            let frame: *mut AnyObject = msg_send![content, superview];
            tree(out, if frame.is_null() { content } else { frame }, 1);
        }
    }
}

unsafe fn tree(out: &mut String, view: *mut AnyObject, depth: usize) {
    let Some(view) = view.as_ref() else {
        return;
    };
    let opaque: bool = msg_send![view, isOpaque];
    let wants: bool = msg_send![view, wantsLayer];
    let hidden: bool = msg_send![view, isHidden];
    let alpha: f64 = msg_send![view, alphaValue];
    let frame: NSRect = msg_send![view, frame];
    let layer: *mut AnyObject = msg_send![view, layer];
    let mut extra = String::new();
    if let Some(glass) = AnyClass::get(c"NSGlassEffectView") {
        let is: bool = msg_send![view, isKindOfClass: glass];
        if is {
            let style: isize = msg_send![view, style];
            let radius: f64 = msg_send![view, cornerRadius];
            let appearance: *mut AnyObject = msg_send![view, appearance];
            let name = appearance
                .as_ref()
                .map(|a| {
                    let n: *mut NSString = msg_send![a, name];
                    (*n).to_string()
                })
                .unwrap_or_else(|| "inherited".into());
            let window: *mut AnyObject = msg_send![view, window];
            let _ = write!(
                extra,
                " GLASS style {style} radius {radius} appearance {name} inWindow {}",
                !window.is_null()
            );
        }
    }
    let _ = writeln!(
        out,
        "{:indent$}{} frame {:.0},{:.0} {:.0}x{:.0} opaque {opaque} wantsLayer {wants} hidden {hidden} alpha {alpha:.2}{extra}",
        "",
        view.class().name().to_string_lossy(),
        frame.origin.x,
        frame.origin.y,
        frame.size.width,
        frame.size.height,
        indent = depth * 2,
    );
    if let Some(layer) = layer.as_ref() {
        layers(out, layer, depth + 1, 3);
    }
    let subviews: *mut NSArray<AnyObject> = msg_send![view, subviews];
    if let Some(subviews) = subviews.as_ref() {
        for child in subviews.iter() {
            tree(out, Retained::as_ptr(&child) as *mut AnyObject, depth + 1);
        }
    }
}

unsafe fn layers(out: &mut String, layer: &AnyObject, depth: usize, left: usize) {
    let opaque: bool = msg_send![layer, isOpaque];
    let opacity: f32 = msg_send![layer, opacity];
    let filters: *mut NSArray<AnyObject> = msg_send![layer, filters];
    let filters = filters
        .as_ref()
        .map(|list| {
            list.iter()
                .map(|filter| {
                    let text: *mut NSString = msg_send![&*filter, description];
                    (*text).to_string()
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "{:indent$}· layer {} opaque {opaque} opacity {opacity:.2} filters [{filters}]",
        "",
        layer.class().name().to_string_lossy(),
        indent = depth * 2,
    );
    if left == 0 {
        return;
    }
    let sublayers: *mut NSArray<AnyObject> = msg_send![layer, sublayers];
    if let Some(sublayers) = sublayers.as_ref() {
        for child in sublayers.iter() {
            layers(out, &child, depth + 1, left - 1);
        }
    }
}
