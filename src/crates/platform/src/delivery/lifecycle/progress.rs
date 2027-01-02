//! Read-only projection for the caller's own message history. Never refresh
//! a channel, load a transcript, or expose the prompt fingerprint here.
use super::*;

fn read(path: PathBuf) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn progress(record: Value, start: bool) -> Option<Value> {
    let trace = record.get("trace")?;
    let receipt = &record["receipt"];
    let turn = receipt
        .get("turnId")
        .filter(|v| v.is_string())
        .unwrap_or(&trace["turn"]);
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
        progress(read(self.attempt_path(provider, session, request))?, false)
    }
}
impl SessionStarts {
    pub fn start_progress(&self, provider: Provider, request: &str) -> Option<Value> {
        if !valid_uuid(request) {
            return None;
        }
        // Starts are journalled under the offer, while the outbox follows
        // the actual session. Only a Build receipt may cross this boundary.
        let find = |source| read(starts::start::receipt_path(&self.receipts, source, request));
        let record = find(provider).or_else(|| {
            if provider != Provider::Cursor {
                return None;
            }
            let record = find(Provider::Grok)?;
            let receipt = &record["receipt"];
            (receipt["provider"] == provider.as_str() && receipt["channel"] == "agentHost")
                .then_some(record)
        })?;
        progress(record, true)
    }
}
