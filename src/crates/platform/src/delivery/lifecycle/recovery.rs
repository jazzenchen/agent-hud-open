//! Never add or resume a prompt. Ask Desktop to drain its own queue once,
//! only for the original submission after its previous owner left.
use super::*;
use rusqlite::{Connection, OpenFlags};

fn queued(data: &Path, thread: &str, request: &str) -> Option<bool> {
    let Ok(db) = Connection::open_with_flags(
        data.join("queue_1.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return None;
    };
    let _ = db.busy_timeout(Duration::from_millis(50));
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM queued_items WHERE thread_id=?1
        AND json_extract(payload_json,'$.UserInput.client_id')=?2)",
        [thread, &format!("agent-hud:{request}")],
        |row| row.get(0),
    )
    .ok()
}

impl Watch {
    pub(super) fn recoverable(
        &mut self,
        clients: &LocalClients,
        starts: &SessionStarts,
        session: Option<&Value>,
    ) -> Option<String> {
        if !self.held || self.trace.turn.is_some() || self.trace.wake_requested {
            return None;
        }
        let row = session?;
        if row["state"] != "idle"
            || row["liveFacts"]["outcome"] != "completed"
            || !row["parentId"].is_null()
        {
            return None;
        }
        let thread = self.thread.as_deref().filter(|id| valid_uuid(id))?;
        let data = &clients.paths.codex_data;
        if codex_pinned() == Some(agent_hud_agents::brand::Kind::Cli)
            || codex::thread_open(data, thread)
            || !starts.desktop(Provider::Codex)
        {
            return None;
        }
        // A successful read with no matching item rules out a wake. Only
        // turn evidence can settle the message. A busy DB gets another look.
        if !queued(data, thread, &self.request)? {
            self.held = false;
            return None;
        }
        if !codex::thread_active(data, thread) || !codex::completed(data, thread) {
            return None;
        }
        Some(thread.into())
    }
}
pub(super) fn wake(clients: &LocalClients, starts: &SessionStarts, thread: &str) {
    if codex::thread_open(&clients.paths.codex_data, thread) {
        return;
    }
    let _ = starts
        .runner
        .open(&format!("codex://threads/wake/{thread}"));
}
