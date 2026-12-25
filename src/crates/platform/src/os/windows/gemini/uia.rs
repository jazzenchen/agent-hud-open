//! Low-level Windows UI Automation (IUIAutomation) helpers for Gemini Desktop.
use std::time::Instant;
use windows::core::BSTR;
use windows::Win32::Foundation::{HWND, RPC_E_CHANGED_MODE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationTreeWalker, IUIAutomationValuePattern, UIA_ButtonControlTypeId,
    UIA_InvokePatternId, UIA_ListItemControlTypeId, UIA_TextControlTypeId, UIA_ValuePatternId,
    UIA_CONTROLTYPE_ID,
};

const GEMINI_HOST: &str = "gemini.google.com";

pub struct ComGuard {
    uninit: bool,
}

impl ComGuard {
    pub fn init() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self { uninit: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self { uninit: false })
        } else {
            Err(format!("CoInitializeEx failed: {hr:?}"))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninit {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn automation() -> Result<IUIAutomation, String> {
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
        .map_err(|e| format!("CUIAutomation init failed: {e}"))
}

pub fn element_from_hwnd(
    auto: &IUIAutomation,
    hwnd: windows_sys::Win32::Foundation::HWND,
) -> Result<IUIAutomationElement, String> {
    unsafe { auto.ElementFromHandle(HWND(hwnd)) }
        .map_err(|e| format!("ElementFromHandle failed: {e}"))
}

pub fn control_type(el: &IUIAutomationElement) -> Option<UIA_CONTROLTYPE_ID> {
    unsafe { el.CurrentControlType() }.ok()
}

pub fn name(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentName() }
        .map(|s| s.to_string())
        .unwrap_or_default()
}

pub fn automation_id(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentAutomationId() }
        .map(|s| s.to_string())
        .unwrap_or_default()
}

pub fn value(el: &IUIAutomationElement) -> Option<String> {
    let pat: IUIAutomationValuePattern = unsafe { el.GetCurrentPatternAs(UIA_ValuePatternId) }.ok()?;
    unsafe { pat.CurrentValue() }.ok().map(|s| s.to_string())
}

pub fn set_value(el: &IUIAutomationElement, text: &str) -> Result<(), String> {
    let pat: IUIAutomationValuePattern = unsafe { el.GetCurrentPatternAs(UIA_ValuePatternId) }
        .map_err(|e| format!("ValuePattern unavailable: {e}"))?;
    unsafe { pat.SetValue(&BSTR::from(text)) }.map_err(|e| format!("SetValue failed: {e}"))
}

pub fn invoke(el: &IUIAutomationElement) -> Result<(), String> {
    let pat: IUIAutomationInvokePattern = unsafe { el.GetCurrentPatternAs(UIA_InvokePatternId) }
        .map_err(|e| format!("InvokePattern unavailable: {e}"))?;
    unsafe { pat.Invoke() }.map_err(|e| format!("Invoke failed: {e}"))
}

pub fn children(
    walker: &IUIAutomationTreeWalker,
    el: &IUIAutomationElement,
) -> Vec<IUIAutomationElement> {
    let mut out = Vec::new();
    let Ok(mut cur) = (unsafe { walker.GetFirstChildElement(el) }) else {
        return out;
    };
    loop {
        let next = unsafe { walker.GetNextSiblingElement(&cur) };
        out.push(cur);
        match next {
            Ok(n) => cur = n,
            Err(_) => break,
        }
        if out.len() >= 512 {
            break;
        }
    }
    out
}

pub struct UsageSnapshot {
    pub labels: Vec<String>,
    pub reload: Option<IUIAutomationElement>,
}

pub fn read_usage_pane(
    auto: &IUIAutomation,
    root: &IUIAutomationElement,
    deadline: Instant,
) -> Result<UsageSnapshot, String> {
    let walker = unsafe { auto.ControlViewWalker() }.map_err(|e| e.to_string())?;
    let mut labels = Vec::new();
    let mut reload = None;
    let mut stack = vec![root.clone()];
    let mut visited = 0usize;
    while let Some(node) = stack.pop() {
        if Instant::now() > deadline || visited > 3000 {
            break;
        }
        visited += 1;
        match control_type(&node) {
            Some(ct) if ct == UIA_TextControlTypeId => {
                let s = name(&node);
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    labels.push(trimmed.to_string());
                }
            }
            Some(ct) if ct == UIA_ListItemControlTypeId => {
                let s = name(&node);
                let trimmed = s.trim();
                if trimmed.contains('%')
                    || trimmed.contains("重置时间")
                    || trimmed.contains("Resets")
                {
                    labels.push(trimmed.to_string());
                }
                stack.extend(children(&walker, &node).into_iter().rev());
            }
            Some(ct) if ct == UIA_ButtonControlTypeId => {
                let s = name(&node);
                if reload.is_none()
                    && (s.eq_ignore_ascii_case("Refresh")
                        || s.eq_ignore_ascii_case("Reload")
                        || s == "刷新")
                {
                    reload = Some(node);
                }
            }
            _ => {
                stack.extend(children(&walker, &node).into_iter().rev());
            }
        }
    }
    Ok(UsageSnapshot { labels, reload })
}

fn gemini_path(url: &str) -> Option<&str> {
    let rest = url
        .trim()
        .strip_prefix("https://")
        .or_else(|| url.trim().strip_prefix("http://"))?;
    let path = rest.strip_prefix(GEMINI_HOST)?;
    let path = path.split(['?', '#']).next().unwrap_or(path);
    Some(path.trim_end_matches('/'))
}

pub fn parse_conversation_url(url: &str) -> Option<String> {
    let path = gemini_path(url)?;
    let tail = if let Some(after) = path.strip_prefix("/app/") {
        after
    } else if let Some(after_u) = path.strip_prefix("/u/") {
        let (_, rest) = after_u.split_once("/app/")?;
        rest
    } else {
        return None;
    };
    let raw = tail.split('/').next()?;
    let normalized = if raw.starts_with("c_") {
        raw.to_string()
    } else {
        format!("c_{raw}")
    };
    if agent_hud_agents::gemini::valid_id(&normalized) {
        Some(normalized)
    } else {
        None
    }
}

pub fn is_new_chat_url(url: &str) -> bool {
    let Some(path) = gemini_path(url) else {
        return false;
    };
    if path.is_empty() || path == "/app" {
        return true;
    }
    if let Some(after_u) = path.strip_prefix("/u/") {
        let parts: Vec<&str> = after_u.split('/').collect();
        return matches!(parts.as_slice(), [_] | [_, "app"]);
    }
    false
}

pub fn is_blank_placeholder(raw: &str) -> bool {
    let s = raw.trim();
    s.is_empty()
        || matches!(
            s,
            "问问 Gemini"
                | "接着提问"
                | "Ask Gemini"
                | "Ask a follow-up"
                | "Enter a prompt for Gemini"
                | "Enter a prompt here"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_url(path: &str) -> String {
        format!("{}{}{}", "https://", GEMINI_HOST, path)
    }

    #[test]
    fn parses_conversation_and_new_chat_urls() {
        assert_eq!(
            parse_conversation_url(&mk_url("/app/cd564e4fa6cd6143?pli=1")),
            Some("c_cd564e4fa6cd6143".into())
        );
        assert_eq!(
            parse_conversation_url(&mk_url("/u/1/app/1234567890abcdef")),
            Some("c_1234567890abcdef".into())
        );
        assert_eq!(parse_conversation_url(&mk_url("/app")), None);
        assert!(is_new_chat_url(&mk_url("/app")));
        assert!(is_new_chat_url(&mk_url("/app?pli=1")));
        assert!(is_new_chat_url(&mk_url("/u/0/app")));
        assert!(!is_new_chat_url(&mk_url("/app/cd564e4fa6cd6143")));
    }

    #[test]
    fn recognizes_zh_and_en_placeholders() {
        assert!(is_blank_placeholder(""));
        assert!(is_blank_placeholder("  问问 Gemini\n"));
        assert!(is_blank_placeholder("接着提问\n"));
        assert!(is_blank_placeholder("Ask Gemini"));
        assert!(!is_blank_placeholder("hello gemini"));
    }

    #[test]
    #[ignore]
    fn windows_gemini_live_uia_read() {
        let hwnd = super::super::main_window().expect("Gemini Desktop main window should be open");
        let _com = ComGuard::init().expect("COM init");
        let auto = automation().expect("IUIAutomation");
        let view = super::super::chat::View::read(&auto, hwnd).expect("View::read");
        eprintln!(
            "LIVE_UIA: cid={:?} title={:?} blank={} input={} running={} copies={} sidebar={}",
            view.conversation_id,
            view.title,
            view.blank,
            view.input.is_some(),
            view.running,
            view.copy_buttons,
            view.sidebar_links.len(),
        );
        assert!(view.input.is_some() || !view.sidebar_links.is_empty());
    }
}
