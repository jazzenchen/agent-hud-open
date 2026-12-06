//! The glass lab on a Mac: one glass view at the back of the lab window's
//! content view, under the page, made and set as the controls ask.
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol};
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView, NSWindow, NSWindowOrderingMode};
use objc2_foundation::{NSArray, NSRect, NSString};

use super::LabOptions;

#[path = "macos_dump.rs"]
mod dump;

const NAME: &str = "agent-hud-glass-lab";

pub(super) fn apply(window: &tauri::WebviewWindow, options: LabOptions) -> Result<String, String> {
    let held = window.clone();
    let run = move || -> String {
        let (Some(_), Ok(pointer)) = (MainThreadMarker::new(), held.ns_window()) else {
            return "no native window".into();
        };
        // SAFETY: the cloned window keeps its native window alive; every
        // view below is borrowed, never owned (see the HUD glass trial).
        unsafe {
            let native = &*pointer.cast::<NSWindow>();
            lay(native, &options);
            native.invalidateShadow();
            dump::window(&*pointer.cast::<AnyObject>())
        }
    };
    if MainThreadMarker::new().is_some() {
        return Ok(run());
    }
    let (send, receive) = std::sync::mpsc::channel();
    window
        .run_on_main_thread(move || {
            let _ = send.send(run());
        })
        .map_err(|e| e.to_string())?;
    receive.recv().map_err(|e| e.to_string())
}

unsafe fn named(view: &NSView) -> bool {
    let identifier: *mut NSString = msg_send![view, identifier];
    identifier
        .as_ref()
        .is_some_and(|identifier| identifier.to_string() == NAME)
}

unsafe fn lay(native: &NSWindow, options: &LabOptions) {
    native.setOpaque(options.opaque);
    let content: *mut NSView = msg_send![native, contentView];
    let Some(content) = content.as_ref() else {
        return;
    };
    // Take away the glass laid before, the lab's own and any the app laid.
    let glass_class = AnyClass::get(c"NSGlassEffectView");
    let visual_class = AnyClass::get(c"NSVisualEffectView");
    for view in content.subviews().iter() {
        let glass = glass_class.is_some_and(|class| view.isKindOfClass(class));
        let visual = visual_class.is_some_and(|class| view.isKindOfClass(class));
        if named(&view) || glass || visual {
            view.removeFromSuperview();
        }
    }
    hide_web_backdrops(content, options.hide_web_backdrops);
    let class = match options.kind.as_str() {
        "glass" => glass_class,
        "visual" => visual_class,
        _ => None,
    };
    let Some(class) = class else {
        return;
    };
    let glass: Retained<NSView> = msg_send![class, new];
    let _: () = msg_send![&*glass, setIdentifier: &*NSString::from_str(NAME)];
    let bounds = content.bounds();
    let inset = options.inset.max(0.);
    glass.setFrame(NSRect::new(
        objc2_foundation::NSPoint::new(bounds.origin.x + inset, bounds.origin.y + inset),
        objc2_foundation::NSSize::new(
            (bounds.size.width - 2. * inset).max(1.),
            (bounds.size.height - 2. * inset).max(1.),
        ),
    ));
    glass.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    if options.kind == "glass" {
        let _: () = msg_send![&*glass, setStyle: options.style];
        let _: () = msg_send![&*glass, setCornerRadius: options.radius];
        if let Some([r, g, b, a]) = options.tint {
            let colors = AnyClass::get(c"NSColor").expect("NSColor");
            let tint: *mut AnyObject =
                msg_send![colors, colorWithSRGBRed: r, green: g, blue: b, alpha: a];
            let _: () = msg_send![&*glass, setTintColor: tint];
        }
    } else {
        let _: () = msg_send![&*glass, setMaterial: options.material];
        let _: () = msg_send![&*glass, setBlendingMode: options.blending];
        // Always active, as in a window that is not key.
        let _: () = msg_send![&*glass, setState: 1isize];
        if options.radius > 0. {
            let _: () = msg_send![&*glass, setWantsLayer: true];
            let layer: *mut AnyObject = msg_send![&*glass, layer];
            if let Some(layer) = layer.as_ref() {
                let _: () = msg_send![layer, setCornerRadius: options.radius];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        }
    }
    if let (Some(dark), Some(appearances)) = (options.dark, AnyClass::get(c"NSAppearance")) {
        let name = NSString::from_str(if dark {
            "NSAppearanceNameDarkAqua"
        } else {
            "NSAppearanceNameAqua"
        });
        let appearance: *mut AnyObject = msg_send![appearances, appearanceNamed: &*name];
        let _: () = msg_send![&*glass, setAppearance: appearance];
    }
    content.addSubview_positioned_relativeTo(&glass, NSWindowOrderingMode::Below, None);
}

/// The web view's own backdrop layers (macOS 26 lays some for its scroll
/// edges) and its scroll pockets, hidden or shown again.
unsafe fn hide_web_backdrops(content: &NSView, hide: bool) {
    let Some(web) = AnyClass::get(c"WKWebView") else {
        return;
    };
    for view in content.subviews().iter() {
        if view.isKindOfClass(web) {
            views(&view, hide);
        }
    }
}

unsafe fn views(view: &NSView, hide: bool) {
    let name = view.class().name().to_string_lossy();
    if name.contains("ScrollPocket") || name.contains("HardPocket") {
        view.setHidden(hide);
    }
    let layer: *mut AnyObject = msg_send![view, layer];
    if let Some(layer) = layer.as_ref() {
        layers(layer, hide);
    }
    for child in view.subviews().iter() {
        views(&child, hide);
    }
}

unsafe fn layers(layer: &AnyObject, hide: bool) {
    if layer.class().name().to_string_lossy().contains("Backdrop") {
        let _: () = msg_send![layer, setHidden: hide];
    }
    let sublayers: *mut NSArray<AnyObject> = msg_send![layer, sublayers];
    if let Some(sublayers) = sublayers.as_ref() {
        for child in sublayers.iter() {
            layers(&child, hide);
        }
    }
}

/// Every window's view tree, the app's own included, written to
/// agenthud-glass-lab.log in the temp folder every 4 s while the lab is open.
pub(super) fn watch(app: &tauri::AppHandle) {
    use tauri::Manager;
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(4000));
        if app.get_webview_window(super::LAB).is_none() {
            return;
        }
        let _ = app.run_on_main_thread(|| {
            let path = std::env::temp_dir().join("agenthud-glass-lab.log");
            let _ = std::fs::write(path, dump::all_windows());
        });
    });
}

/// Comparison window 5: the window's page inside the glass's own content
/// view (the one place AppKit promises glass and z-order for) instead of
/// beside it. Only on the main thread through `window`.
pub(super) fn nest(window: &tauri::WebviewWindow) -> Result<(), String> {
    let held = window.clone();
    window
        .run_on_main_thread(move || {
            let (Some(_), Ok(pointer), Some(class)) = (
                MainThreadMarker::new(),
                held.ns_window(),
                AnyClass::get(c"NSGlassEffectView"),
            ) else {
                return;
            };
            // SAFETY: the window lives while Tauri runs this; the page's
            // parent view is retained across the swap, so taking it out of
            // the window does not free it.
            unsafe {
                let native = &*pointer.cast::<NSWindow>();
                let parent: *mut NSView = msg_send![native, contentView];
                let Some(parent) = Retained::retain(parent) else {
                    return;
                };
                let glass: Retained<NSView> = msg_send![class, new];
                let _: () = msg_send![&*glass, setStyle: 0isize];
                glass.setFrame(parent.frame());
                native.setContentView(Some(&glass));
                let _: () = msg_send![&*glass, setContentView: &*parent];
                native.setOpaque(false);
            }
        })
        .map_err(|e| e.to_string())
}

/// The glass the comparison windows lay: Liquid Glass.
pub(super) const COMPARED_GLASS: &str = "glass";
