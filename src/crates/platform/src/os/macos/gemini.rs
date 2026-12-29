//! Read quota labels in Usage limits and identify native Task controls.
//! Never open a window or request macOS access in the background.
mod chat;
pub(crate) mod embedded;
mod route;
mod tasks;
use agent_hud_core::l10n::tr;
pub use chat::{gemini_chat, gemini_task_origin};
use core_foundation::{
    array::CFArray,
    base::{CFType, CFTypeRef, TCFType},
    string::{CFString, CFStringRef},
};
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;
pub use route::install_gemini;
pub(crate) use route::{available, bound, submit};
use serde_json::Value;
use std::time::{Duration, Instant};
pub use tasks::GeminiTasks;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
    fn AXIsProcessTrustedWithOptions(options: core_foundation::dictionary::CFDictionaryRef)
        -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        name: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementPerformAction(element: CFTypeRef, name: CFStringRef) -> i32;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, timeout: f32) -> i32;
}

/// Only the local Gemini settings dialog can request the asynchronous
/// system prompt. The caller must recheck after returning from Settings.
pub fn gemini_accessibility(prompt: bool) -> bool {
    use core_foundation::{boolean::CFBoolean, dictionary::CFDictionary};
    unsafe {
        if !prompt || AXIsProcessTrusted() {
            return AXIsProcessTrusted();
        }
        let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
        AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef())
    }
}

fn attribute(node: &CFType, name: &str) -> Option<CFType> {
    let mut raw = std::ptr::null();
    // AX Copy returns an owned Core Foundation object on success.
    unsafe {
        let code = AXUIElementCopyAttributeValue(
            node.as_CFTypeRef(),
            CFString::new(name).as_concrete_TypeRef(),
            &mut raw,
        );
        (code == 0 && !raw.is_null()).then(|| CFType::wrap_under_create_rule(raw))
    }
}
fn text(node: &CFType, key: &str) -> Option<String> {
    Some(
        attribute(node, key)?
            .downcast_into::<CFString>()?
            .to_string(),
    )
}
fn children(node: &CFType, key: &str) -> Vec<CFType> {
    let Some(array) = attribute(node, key).and_then(|v| v.downcast_into::<CFArray>()) else {
        return vec![];
    };
    // AXWindows and AXChildren return arrays of AXUIElements. Retain each
    // before the array drops.
    array
        .get_all_values()
        .into_iter()
        .map(|v| unsafe { CFType::wrap_under_get_rule(v) })
        .collect()
}
fn open_usage_limits() -> String {
    tr!("Open Settings → Usage limits in Gemini Desktop and refresh again.")
}

fn application() -> Result<CFType, String> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
        agent_hud_agents::gemini::BUNDLE,
    ));
    let app = apps.firstObject().ok_or_else(open_usage_limits)?;
    let pid = app.processIdentifier();
    if pid <= 0 {
        return Err(open_usage_limits());
    }
    let root = unsafe {
        if !AXIsProcessTrusted() {
            return Err(tr!("To read usage and detect Task approvals, allow Agent HUD in System Settings → Privacy & Security → Accessibility, then refresh."));
        }
        let raw = AXUIElementCreateApplication(pid);
        if raw.is_null() {
            return Err(open_usage_limits());
        }
        CFType::wrap_under_create_rule(raw)
    };
    Ok(root)
}
pub(crate) fn usage(refresh: bool) -> Result<Value, String> {
    let root = application()?;
    let window = children(&root, "AXWindows")
        .into_iter()
        .find(|w| text(w, "AXTitle").as_deref() == Some("Usage limits"))
        .ok_or_else(open_usage_limits)?;
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut pressed = false;
    loop {
        if text(&window, "AXTitle").as_deref() != Some("Usage limits") {
            return Err(open_usage_limits());
        }
        let mut stack = vec![window.clone()];
        let mut labels = vec![];
        let mut reload = None;
        while let Some(node) = stack.pop() {
            if Instant::now() >= deadline {
                return Err("Gemini usage refresh timed out".into());
            }
            unsafe {
                AXUIElementSetMessagingTimeout(node.as_CFTypeRef(), 0.4);
            }
            match text(&node, "AXRole").as_deref() {
                Some("AXStaticText") => {
                    if let Some(value) = text(&node, "AXValue") {
                        labels.push(value);
                    }
                }
                Some("AXButton") if text(&node, "AXDescription").as_deref() == Some("Reload") => {
                    reload = Some(node);
                }
                Some("AXWindow" | "AXGroup" | "AXSplitGroup" | "AXScrollArea" | "AXToolbar") => {
                    stack.extend(children(&node, "AXChildren").into_iter().rev())
                }
                _ => {}
            }
        }
        let button = reload.ok_or_else(open_usage_limits)?;
        let enabled = attribute(&button, "AXEnabled")
            .and_then(|v| v.downcast_into::<core_foundation::boolean::CFBoolean>())
            .is_some_and(bool::from);
        if enabled && (!refresh || pressed) {
            // Reload can become enabled before SwiftUI replaces the previous
            // sample. Never present a stale pane as a successful manual read.
            let value = labels.join(" ");
            if !refresh || value.contains("Updated just now") {
                return Ok(Value::String(value));
            }
        }
        if refresh && !pressed && enabled {
            // A manual HUD refresh may press only this pane's Reload button.
            if unsafe {
                AXUIElementPerformAction(
                    button.as_CFTypeRef(),
                    CFString::new("AXPress").as_concrete_TypeRef(),
                )
            } != 0
            {
                return Err(open_usage_limits());
            }
            pressed = true;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}
