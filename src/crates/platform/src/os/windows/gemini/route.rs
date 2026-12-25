//! Windows Gemini Desktop routing and availability checks.
use super::chat;
use crate::delivery::Failure;
use agent_hud_agents::gemini::valid_id;
use agent_hud_core::conversation_feed::Sink;
use serde_json::Value;
use std::sync::{mpsc, Arc, OnceLock, RwLock, Weak};

type Snapshot = Weak<RwLock<Option<Arc<Value>>>>;
static HOST: OnceLock<(Snapshot, Sink)> = OnceLock::new();

pub fn install_gemini(latest: Snapshot, sink: Sink) {
    let _ = HOST.set((latest, sink));
}

pub(super) fn enabled(snapshot: &Value) -> bool {
    agent_hud_agents::gemini::window_access(&snapshot["settings"])
        && snapshot["providers"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|p| p["id"] == "gemini" && p["enabled"] == true && p["detected"] == true)
        })
}

pub(crate) fn available(id: Option<&str>) -> bool {
    let Some(latest) = HOST.get().and_then(|h| h.0.upgrade()) else {
        return false;
    };
    let Ok(guard) = latest.read() else {
        return false;
    };
    guard.as_ref().is_some_and(|s| {
        enabled(s)
            && id.is_none_or(|id| {
                id.strip_prefix("gemini:").is_some_and(valid_id)
            })
    }) && super::main_window().is_ok()
}

pub(crate) fn bound(id: &str, _call: &str) -> bool {
    available(Some(id))
}

pub(crate) fn submit(
    id: Option<&str>,
    message: &str,
    _origin: Option<&str>,
) -> Result<(String, String), Failure> {
    let (tx, rx) = mpsc::channel();
    let id = id.map(str::to_owned);
    let text = message.to_owned();
    std::thread::Builder::new()
        .name("gemini-chat-win".into())
        .spawn(move || {
            let ack = |result| {
                let _ = tx.send(result);
            };
            if let Err(reason) = chat::run(id.as_deref(), &text, &ack) {
                ack(Err(if reason == chat::UNCERTAIN {
                    Failure::AcceptanceUncertain
                } else {
                    Failure::Unavailable(reason)
                }));
            }
        })
        .map_err(|e| Failure::Unavailable(e.to_string()))?;
    rx.recv().unwrap_or(Err(Failure::AcceptanceUncertain))
}
