//! Gemini for Mac 1.159 exposes the folder permission card as sibling
//! Cancel/Allow buttons. Inspect roles, identifiers and the code-mode document
//! URL, never chat content. Only Gemini can resolve the request.
use super::*;
use std::thread::JoinHandle;

#[derive(Default)]
pub struct GeminiTasks {
    pending: Option<JoinHandle<Option<bool>>>,
}

impl GeminiTasks {
    /// Called by the collector's short look. Never hold the collection gate
    /// while waiting for another application's accessibility server.
    pub fn look(&mut self, enabled: bool) -> Option<bool> {
        if !enabled
            || !unsafe { AXIsProcessTrusted() }
            || !crate::os::app_running(agent_hud_agents::gemini::BUNDLE)
        {
            self.pending = None;
            super::embedded::observe(None);
            return Some(false);
        }
        if self.pending.as_ref().is_some_and(|job| !job.is_finished()) {
            return None;
        }
        let result = self
            .pending
            .take()
            .and_then(|job| job.join().ok().flatten());
        self.pending = std::thread::Builder::new()
            .name("gemini-task".into())
            .spawn(probe)
            .ok();
        result
    }
}

fn permission_pair(ids: &[String]) -> bool {
    ids.iter().any(|s| s == "tab_stop_Allow") && ids.iter().any(|s| s == "tab_stop_Cancel")
}

fn probe() -> Option<bool> {
    let root = application().ok()?;
    let deadline = Instant::now() + Duration::from_millis(1200);
    let mut stack = children(&root, "AXWindows");
    let mut page = None;
    while let Some(node) = stack.pop() {
        if Instant::now() >= deadline {
            return None;
        }
        unsafe {
            AXUIElementSetMessagingTimeout(node.as_CFTypeRef(), 0.2);
        }
        let mut ids = Vec::new();
        for child in children(&node, "AXChildren") {
            match text(&child, "AXRole").as_deref() {
                Some("AXWebArea") => {
                    if page.replace(child).is_some() {
                        super::embedded::observe(None);
                        return None;
                    }
                }
                Some("AXButton") => {
                    if let Some(id) = text(&child, "AXIdentifier") {
                        ids.push(id);
                    }
                }
                Some(
                    "AXGroup" | "AXSplitGroup" | "AXScrollArea" | "AXList" | "AXTable" | "AXRow"
                    | "AXCell" | "AXSheet",
                ) => stack.push(child),
                _ => {}
            }
        }
        if permission_pair(&ids) {
            super::embedded::observe(None);
            return Some(true);
        }
    }
    super::embedded::observe(page.as_ref());
    Some(false)
}

#[test]
fn gemini_requires_both_native_controls_on_the_same_card() {
    let ids = ["tab_stop_Allow".to_string(), "tab_stop_Cancel".to_string()];
    assert!(permission_pair(&ids));
    assert!(!permission_pair(&ids[..1]));
    assert!(!permission_pair(&["Allow".into(), "Cancel".into()]));
}
