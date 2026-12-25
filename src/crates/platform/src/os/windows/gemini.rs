//! Windows Gemini Desktop integration via UI Automation (IUIAutomation).
//! Windows Gemini Desktop (Electron/Chromium) renders gemini.google.com directly
//! and exposes conversation URLs, plaintext titles, sidebar links, and composer
//! ValuePattern controls through UIA without keystrokes or clipboard writes.
mod chat;
pub(crate) mod embedded;
mod route;
mod tasks;
pub(crate) mod uia;

use agent_hud_core::l10n::tr;
pub use chat::{gemini_chat, gemini_task_origin};
pub(crate) use chat::open_conversation;
pub use route::install_gemini;
pub(crate) use route::{available, bound, submit};
use serde_json::Value;
use std::time::{Duration, Instant};
pub(crate) use tasks::ensure_uia_cache_dir;
pub use tasks::GeminiTasks;

const OPEN: &str = "Open Settings → Usage limits in Gemini Desktop and refresh again.";

/// Windows UI Automation does not require a separate system privacy prompt.
pub fn gemini_accessibility(_prompt: bool) -> bool {
    true
}

pub(super) fn main_window() -> Result<windows_sys::Win32::Foundation::HWND, String> {
    super::apps::main_windows(agent_hud_agents::gemini::BUNDLE)
        .into_iter()
        .next()
        .ok_or_else(|| tr!(OPEN))
}

pub(crate) fn usage(refresh: bool) -> Result<Value, String> {
    let hwnd = main_window()?;
    let _com = uia::ComGuard::init()?;
    let auto = uia::automation()?;
    let root = uia::element_from_hwnd(&auto, hwnd)?;
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut pressed = false;
    loop {
        let snap = uia::read_usage_pane(&auto, &root, deadline)?;
        let value = snap.labels.join(" ");
        let looks_like_usage = (value.contains("Current usage") && value.contains("Weekly limit"))
            || (value.contains("当前用量") && value.contains("每周限额"));
        if looks_like_usage && (!refresh || pressed || snap.reload.is_none()) {
            if !refresh
                || !pressed
                || value.contains("Updated just now")
                || value.contains("刚刚更新")
            {
                return Ok(Value::String(value));
            }
        }
        if refresh && !pressed {
            if let Some(button) = snap.reload {
                let _ = uia::invoke(&button);
                pressed = true;
            } else if looks_like_usage {
                return Ok(Value::String(value));
            } else {
                return Err(tr!(OPEN));
            }
        } else if !looks_like_usage {
            return Err(tr!(OPEN));
        }
        if Instant::now() >= deadline {
            return Err("Gemini usage refresh timed out".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}
