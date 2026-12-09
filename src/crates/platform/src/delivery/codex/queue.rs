//! Codex's queue through a short-lived `codex app-server`: `thread/queue/add`
//! writes into the store every Codex on the computer shares, and each Codex
//! from [`QUEUE_FROM`] that holds the thread runs it once the thread is idle.
use super::*;
use agent_hud_agents::codex::brand::QUEUE_FROM;
use std::{collections::BTreeMap, path::PathBuf};

/// Adds a message to Codex's queue through a short-lived app-server.
pub(super) fn enqueue_stdio(
    route: &QueueRoute,
    data: &Path,
    thread: &str,
    text: &str,
    message_id: &str,
    timeout: Duration,
) -> Result<()> {
    let params = serde_json::json!({"threadId":thread,"clientUserMessageId":message_id,
        "input":[{"type":"text","text":text,"text_elements":[]}]});
    enqueue_through(&route.programs(), &route.environment, data, params, timeout)
}

/// [`enqueue_stdio`] with `programs` tried in turn ([`route::queue_order`]):
/// one whose Codex has no queue gives way to the next.
pub(in crate::delivery) fn enqueue_through(
    programs: &[PathBuf],
    environment: &BTreeMap<String, String>,
    data: &Path,
    params: serde_json::Value,
    timeout: Duration,
) -> Result<()> {
    let mut without_queue = Vec::new();
    for program in programs {
        let mut server = process::StdioServer::open(program, data, environment, timeout)?;
        let answer = server.mutation("thread/queue/add", params.clone());
        server.finish();
        match answer {
            Err(failure) if route::lacks_queue(&failure) => {
                without_queue.push(program.display().to_string());
            }
            Err(failure) => return Err(failure),
            Ok(value) if value["queuedSubmission"].is_object() => return Ok(()),
            Ok(_) => return Err(Failure::AcceptanceUncertain),
        }
    }
    Err(if without_queue.is_empty() {
        Failure::Unavailable("Codex executable".into())
    } else {
        Failure::Unsupported(format!(
            "This Codex is too old to take a queued message ({}); Agent HUD needs Codex {QUEUE_FROM} or later: update Codex or set a newer copy in Settings",
            without_queue.join(", ")
        ))
    })
}

/// Why a message Codex queued has not gone in yet: none while some Codex
/// holds the thread, which runs it once idle. Otherwise the desktop app,
/// where it is here (`app`), is asked to open the thread so it runs the
/// queue.
pub(super) fn queued_reason(
    runner: &dyn process::ProcessRunner,
    data: &Path,
    thread: &str,
    app: bool,
) -> Option<String> {
    if thread_open(data, thread) {
        return None;
    }
    Some(
        if app {
            match runner.open(&format!("codex://threads/wake/{thread}")) {
                Ok(()) => "Woke the thread in the Codex app",
                Err(_) => "Queued; the Codex app did not open the thread",
            }
        } else {
            "Queued until Codex opens the thread"
        }
        .into(),
    )
}
