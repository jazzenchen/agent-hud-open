//! macOS native desktop-level transparent window for Agent HUD Desktop Widgets.
use objc2_app_kit::{NSColor, NSWindow, NSWindowCollectionBehavior};
use objc2_web_kit::WKWebView;
use serde_json::Value;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

const CG_DESKTOP_ICON_LEVEL_KEY: i32 = 18;
const CG_FLOATING_LEVEL_KEY: i32 = 5;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowLevelForKey(key: i32) -> i32;
}

fn level_for(layer: &str) -> isize {
    let key = if layer == "floating" {
        CG_FLOATING_LEVEL_KEY
    } else {
        CG_DESKTOP_ICON_LEVEL_KEY
    };
    // SAFETY: CoreGraphics C function taking a constant CGWindowLevelKey.
    unsafe { CGWindowLevelForKey(key) as isize }
}

fn configure_window(window: &tauri::WebviewWindow, layer: String) {
    let held = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(pointer) = held.ns_window() else {
            return;
        };
        if pointer.is_null() {
            return;
        }
        // SAFETY: `held` keeps the NSWindow alive for this main-thread closure.
        let ns_window = unsafe { &*pointer.cast::<NSWindow>() };
        ns_window.setOpaque(false);
        ns_window.setBackgroundColor(Some(&NSColor::clearColor()));
        ns_window.setHasShadow(true);
        ns_window.setLevel(level_for(&layer));
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        let _ = held.with_webview(|platform| {
            let wv = platform.inner().cast::<WKWebView>();
            if wv.is_null() {
                return;
            }
            let view = unsafe { &*wv };
            unsafe { view.setUnderPageBackgroundColor(Some(&NSColor::clearColor())) };
        });
    });
}

pub(super) fn open(app: &tauri::AppHandle, widget: &Value) -> Result<(), String> {
    let id = widget["id"].as_str().ok_or("Widget id is missing")?;
    let label = super::label_for(id);
    let layer = widget["layer"].as_str().unwrap_or("desktop").to_owned();
    if let Some(existing) = app.get_webview_window(&label) {
        configure_window(&existing, layer);
        let _ = existing.show();
        return Ok(());
    }
    let width = widget["width"]
        .as_f64()
        .unwrap_or(520.0)
        .clamp(320.0, 960.0);
    let height = 420.0;
    let mut builder = WebviewWindowBuilder::new(
        app,
        &label,
        WebviewUrl::App(format!("index.html?surface=widget&widgetId={id}").into()),
    )
    .title(widget["name"].as_str().unwrap_or("Agent HUD Widget"))
    .inner_size(width, height)
    .transparent(true)
    .decorations(false)
    .shadow(true)
    .resizable(false)
    .skip_taskbar(true);
    if let (Some(x), Some(y)) = (widget["x"].as_f64(), widget["y"].as_f64()) {
        builder = builder.position(x, y);
    } else {
        builder = builder.position(48.0, 80.0);
    }
    let window = builder
        .build()
        .map_err(|e| format!("Could not open desktop widget: {e}"))?;
    configure_window(&window, layer);
    crate::activity::notify(app, &label);
    Ok(())
}

pub(super) fn apply_layer(app: &tauri::AppHandle, widget: &Value) {
    let Some(id) = widget["id"].as_str() else {
        return;
    };
    let label = super::label_for(id);
    let layer = widget["layer"].as_str().unwrap_or("desktop").to_owned();
    if let Some(window) = app.get_webview_window(&label) {
        configure_window(&window, layer);
    }
}
