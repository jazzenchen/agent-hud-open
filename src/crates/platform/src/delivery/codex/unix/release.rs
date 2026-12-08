//! Releasing Codex's queue after a turn that was stopped. Codex runs what
//! is queued when a turn finishes, and keeps it when the turn was
//! interrupted, until another turn finishes; `thread/queue/start` runs the
//! next one (shared daemon of Codex 0.174, Linux, 2026-12-06). Agent HUD
//! sends a queued message in once the turn has ended, however it ended
//! (owner, 2026-12-06).
use super::daemon::Cli;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// Runs the next message queued for `thread`, through the shared daemon:
/// for a thread the daemon has loaded (a terminal's Codex has it, or the
/// daemon started it), or one nothing has loaded, which the daemon loads
/// first. A thread another app holds is left to that app. False where
/// nothing was started.
pub(crate) fn release_queue(data: &Path, thread: &str) -> bool {
    let socket = data.join("app-server-control/app-server-control.sock");
    let Ok(mut daemon) = Cli::connect(&socket, Duration::from_secs(3)) else {
        return false;
    };
    let of_thread = json!({"threadId": thread});
    let loaded = daemon.request("thread/loaded/list", json!({}), false);
    let loaded = loaded.is_ok_and(|page: Value| {
        let ids = page["data"].as_array();
        ids.is_some_and(|ids| ids.iter().any(|id| id == thread))
    });
    if !loaded {
        if crate::delivery::codex::thread_open(data, thread) {
            return false;
        }
        if daemon
            .request("thread/resume", of_thread.clone(), true)
            .is_err()
        {
            return false;
        }
    }
    let waits = daemon.request("thread/queue/list", of_thread.clone(), false);
    if !waits.is_ok_and(|page| page["data"].as_array().is_some_and(|rows| !rows.is_empty())) {
        return false;
    }
    let started = daemon.request("thread/queue/start", of_thread, true);
    started.is_ok_and(|value| value["turn"]["id"].is_string())
}
