//! Read-only projection for the caller's own message history. Never refresh
//! a channel, load a transcript, or expose the prompt fingerprint here.
use super::*;

fn progress(path: PathBuf, start: bool) -> Option<Value> {
    let record: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let trace = record.get("trace")?;
    let receipt = &record["receipt"];
    let turn = trace.get("turn").unwrap_or(&receipt["turnId"]);
    let state = if let Some(outcome) = trace["outcome"].as_str() {
        outcome
    } else if turn.is_string() && matches!(receipt["state"].as_str(), Some("started" | "steered")) {
        "running"
    } else if receipt["channel"] == "queue" && receipt["state"] == "started" && start {
        "queued"
    } else {
        receipt["state"].as_str()?
    };
    // A queue receipt keeps its original timestamp even after a turn takes it.
    // A start receipt has no such clock. Never substitute the submission time.
    let queued = (receipt["channel"] == "queue"
        && matches!(receipt["state"].as_str(), Some("queued" | "started")))
    .then(|| receipt["atMs"].as_u64())
    .flatten();
    Some(serde_json::json!({
        "state":state,
        "turnId":turn,
        "queuedAtMs":queued,
        "startedAtMs":trace["startedAtMs"],
        "endedAtMs":trace["endedAtMs"],
        "wakeRequested":trace["wakeRequested"]==true
    }))
}

impl LocalClients {
    pub fn send_progress(&self, provider: Provider, session: &str, request: &str) -> Option<Value> {
        progress(self.attempt_path(provider, session, request), false)
    }
}
impl SessionStarts {
    pub fn start_progress(&self, provider: Provider, request: &str) -> Option<Value> {
        if !valid_uuid(request) {
            return None;
        }
        progress(
            starts::start::receipt_path(&self.receipts, provider, request),
            true,
        )
    }
}
