//! The commit the sender's folder is at (agent-hud-open #105), read before
//! the messages are locked: `git status` may take a moment, and every call
//! waits on that lock.
use super::*;
use agent_hud_platform::repo::{self, Commit};
use std::time::Duration;

/// Where the commit rides in a call's params.
const KEY: &str = "senderCommit";
/// How long `git status` may take before the message goes without it.
const WAIT: Duration = Duration::from_secs(1);

/// `params` with the commit its caller's folder is at, for a call that sends
/// (`send_message`, `start_session`) from a folder in a git work tree. One
/// the relay sent is dropped: only the host reads it.
pub fn with_sender_commit(params: &Value, snapshot: &Value) -> Value {
    let mut params = params.clone();
    if let Some(params) = params.as_object_mut() {
        params.remove(KEY);
    }
    if !matches!(
        params["name"].as_str(),
        Some("send_message" | "start_session")
    ) {
        return params;
    }
    let caller = &params["caller"];
    let folder = caller["client"]
        .as_str()
        .zip(caller["sessionId"].as_str())
        .and_then(|(client, id)| find_in(snapshot, client, id))
        .and_then(|session| session["cwd"].as_str().or(session["project"].as_str()))
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from);
    if let Some(commit) = folder.and_then(|folder| repo::commit(&folder, WAIT)) {
        params[KEY] = json!(commit);
    }
    params
}

/// The commit `with_sender_commit` put in `params`, if it found one.
pub(crate) fn sender_commit(params: &Value) -> Option<Commit> {
    serde_json::from_value(params[KEY].clone()).ok()
}
