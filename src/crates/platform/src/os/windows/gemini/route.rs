//! Windows Gemini Desktop routing and availability checks.
use super::chat;
use crate::delivery::Failure;
use agent_hud_agents::gemini::valid_id;
use agent_hud_core::conversation_feed::{Batch, Fact, Item, Kind, Role, Sink};
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc, OnceLock, RwLock, Weak,
    },
    time::SystemTime,
};

type Snapshot = Weak<RwLock<Option<Arc<Value>>>>;
static HOST: OnceLock<(Snapshot, Sink)> = OnceLock::new();
static FACT_OFFSET: AtomicU64 = AtomicU64::new(1);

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
        enabled(s) && id.is_none_or(|id| id.strip_prefix("gemini:").is_some_and(valid_id))
    }) && super::main_window().is_ok()
}

pub(crate) fn bound(id: &str, _call: &str) -> bool {
    available(Some(id))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn deliver_facts(session: &str, end_offset: u64, facts: Vec<Fact>) {
    let Some((_, sink)) = HOST.get() else {
        return;
    };
    let _ = sink.deliver(Batch {
        source: "gemini".into(),
        session: session.to_owned(),
        path: PathBuf::from(session),
        end_offset,
        facts,
    });
}

fn next_offset() -> u64 {
    FACT_OFFSET.fetch_add(1, Ordering::Relaxed)
}

pub(super) fn emit_turn_started(session: &str, turn: &str, prompt: &str, at_ms: i64) {
    deliver_facts(
        session,
        next_offset(),
        vec![Fact::TurnStarted {
            turn: turn.to_owned(),
            prompt: Some(prompt.to_owned()),
            origin: None,
            at_ms: Some(at_ms),
        }],
    );
}

pub(super) fn emit_turn_finished(session: &str, turn: &str, answer: Option<String>) {
    let at_ms = Some(now_ms());
    let mut facts = Vec::new();
    let outcome = if let Some(text) = answer.filter(|s| !s.trim().is_empty()) {
        facts.push(Fact::Item(Item {
            turn: Some(turn.to_owned()),
            id: turn.to_owned(),
            order: 1,
            role: Role::Assistant,
            kind: Kind::Text,
            text,
            detail: None,
            at_ms,
        }));
        "completed"
    } else {
        "interrupted"
    };
    facts.push(Fact::TurnEnded {
        turn: turn.to_owned(),
        at_ms,
        outcome: Some(outcome.into()),
    });
    deliver_facts(session, next_offset(), facts);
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
