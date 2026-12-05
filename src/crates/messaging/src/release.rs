//! A queued message goes in once the recipient's turn has ended, whether
//! that turn finished or was stopped (owner, 2026-12-06). Most clients do
//! that themselves. Codex keeps its queue after a turn that was stopped,
//! so Agent HUD has it run the next message (`codex_release_queue`).
use super::*;
use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

/// The stopped turns a release was asked for, by session and turn: each is
/// asked once in a run of the app.
static ASKED: Mutex<Option<HashSet<(String, String)>>> = Mutex::new(None);

impl Messaging {
    /// Has Codex run what it keeps queued for each idle session whose last
    /// turn was stopped and that a message of Agent HUD's still waits in.
    pub(crate) fn release_after_a_stop(&mut self, host: &Host<'_>) {
        let waits = |message: &&Message| {
            message.kind == Kind::Send && message.state == "queued" && message.to.client == "codex"
        };
        let mut sessions: Vec<String> = Vec::new();
        for message in self.journal.messages().filter(waits) {
            if !sessions.contains(&message.to.session_id) {
                sessions.push(message.to.session_id.clone());
            }
        }
        for session in sessions {
            let Some(row) = find_in(host.snapshot, "codex", &session) else {
                continue;
            };
            let live = &row["liveFacts"];
            let stopped = state(row) == "idle" && live["outcome"] == "interrupted";
            let Some(turn) = live["turnId"].as_str().filter(|_| stopped) else {
                continue;
            };
            let first = {
                let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
                let asked = asked.get_or_insert_with(HashSet::new);
                asked.insert((session.clone(), turn.to_owned()))
            };
            if first {
                self.clients.codex_release_queue(&session);
            }
        }
    }
}
