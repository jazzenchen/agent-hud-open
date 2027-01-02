//! Codex's queue through a short-lived `codex app-server`: `thread/queue/add`
//! writes into the store every Codex on the computer shares, and each Codex
//! from [`QUEUE_FROM`] that holds the thread runs it once the thread is idle.
use super::*;
use agent_hud_agents::codex::brand::QUEUE_FROM;
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf};

/// Current Codex echoes our message id. Accept a legacy queue entry id on
/// its own, but never take a different message's receipt for ours.
fn confirms(params: &Value, answer: &Value) -> bool {
    let queued = &answer["queuedSubmission"];
    match queued.get("clientUserMessageId") {
        Some(id) => id.is_string() && id == &params["clientUserMessageId"],
        None => queued["id"].as_str().is_some_and(|id| !id.is_empty()),
    }
}

/// Adds a message to Codex's queue through a short-lived app-server.
pub(super) fn enqueue_stdio(
    route: &QueueRoute,
    data: &Path,
    thread: &str,
    text: &str,
    message_id: &str,
    timeout: Duration,
    server: Option<WarmServer>,
) -> Result<()> {
    let params = serde_json::json!({"threadId":thread,"clientUserMessageId":message_id,
        "input":[{"type":"text","text":text,"text_elements":[]}]});
    let programs = route.programs();
    let warm = server.and_then(|(program, mut server)| {
        if programs.first() == Some(&program) {
            Some(server)
        } else {
            server.finish();
            None
        }
    });
    enqueue_through(&programs, &route.environment, data, params, timeout, warm)
}

/// [`enqueue_stdio`] with `programs` tried in turn ([`route::queue_order`]):
/// one whose Codex has no queue, or that does not start, as where an update
/// has just taken its folder away (agent-hud-open#277), gives way to the
/// next. One that starts and does not answer ends the send.
pub(in crate::delivery) fn enqueue_through(
    programs: &[PathBuf],
    environment: &BTreeMap<String, String>,
    data: &Path,
    params: Value,
    timeout: Duration,
    mut warm: Option<process::StdioServer>,
) -> Result<()> {
    let mut without_queue = Vec::new();
    let mut unstarted = None;
    for program in programs {
        let opened = match warm.take() {
            Some(server) => Ok(server),
            None => process::StdioServer::open(program, data, environment, timeout),
        };
        let mut server = match opened {
            Ok(server) => server,
            Err(Failure::TimedOut) => return Err(Failure::TimedOut),
            Err(failure) => {
                unstarted.get_or_insert(failure);
                continue;
            }
        };
        let answer = server.mutation("thread/queue/add", params.clone());
        server.finish();
        match answer {
            Err(failure) if route::lacks_queue(&failure) => {
                without_queue.push(program.display().to_string());
            }
            Err(failure) => return Err(failure),
            Ok(value) if confirms(&params, &value) => return Ok(()),
            Ok(_) => return Err(Failure::AcceptanceUncertain),
        }
    }
    Err(if without_queue.is_empty() {
        unstarted.unwrap_or_else(|| Failure::Unavailable("Codex executable".into()))
    } else {
        Failure::Unsupported(format!(
            "This Codex is too old to take a queued message ({}); Agent HUD needs Codex {QUEUE_FROM} or later: update Codex or set a newer copy in Settings",
            without_queue.join(", ")
        ))
    })
}

#[test]
fn queue_receipts_identify_the_message_or_a_legacy_entry() {
    use serde_json::json;
    let request = json!({"clientUserMessageId":"agent-hud:mine"});
    let accepts = |queued| confirms(&request, &json!({"queuedSubmission":queued}));
    assert!(accepts(
        json!({"id":"q1","clientUserMessageId":"agent-hud:mine"})
    ));
    assert!(accepts(json!({"id":"q1"})));
    assert!(!accepts(
        json!({"id":"q1","clientUserMessageId":"agent-hud:other"})
    ));
    assert!(!accepts(json!({})));
    assert!(!accepts(Value::Null));
}

/// Why a message Codex queued has not gone in yet. While another program
/// holds the thread it runs the message once idle: the code names that
/// program (`undelivered::held_elsewhere`), so the sender and the person
/// know it waits there, and that a turn stopped there keeps it waiting.
/// Otherwise the desktop app,
/// where it is here (`app`), is asked to open the thread so it runs the
/// queue.
pub(super) fn queued_reason(
    runner: &dyn process::ProcessRunner,
    data: &Path,
    thread: &str,
    app: bool,
) -> Option<String> {
    if thread_open(data, thread) {
        let lock = data
            .join("thread-writer-locks")
            .join(format!("{thread}.lock"));
        let holder = crate::os::file_holder(&lock);
        return Some(crate::delivery::undelivered::held_elsewhere(
            holder.as_deref(),
        ));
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
