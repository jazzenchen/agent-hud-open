//! The route a message takes into Codex's queue when no shared daemon runs:
//! a short-lived app-server of the Codex installed now.
use super::*;

/// How a message reaches Codex's queue without a shared daemon, and the
/// folders its desktop app is looked for in to wake a thread nobody has open.
#[derive(Clone, Debug)]
pub struct QueueRoute {
    pub executable: std::path::PathBuf,
    pub environment: std::collections::BTreeMap<String, String>,
    pub applications: Vec<std::path::PathBuf>,
}
impl QueueRoute {
    /// The Codex to run now: `executable` while it is still there, else the
    /// one this computer has now, so an update that moved it while the app
    /// runs needs no restart (agent-hud-open#231).
    pub(crate) fn program(&self) -> Result<std::path::PathBuf> {
        crate::os::follow_engine(Some(&self.executable), || {
            let home = crate::os::home_dir().ok()?;
            let environment = std::env::vars()
                .filter(|(key, _)| !host::is_path_key(key))
                .chain(self.environment.clone())
                .collect();
            crate::os::find_engine(&home, &environment, "codex")
        })
        .ok_or_else(|| Failure::Unavailable("Codex executable".into()))
    }
}

/// Adds a message to Codex's queue through a short-lived app-server.
pub(in super::super) fn enqueue_stdio(
    route: &QueueRoute,
    data: &std::path::Path,
    thread: &str,
    text: &str,
    message_id: &str,
    timeout: Duration,
) -> Result<()> {
    let mut server =
        process::StdioServer::open(&route.program()?, data, &route.environment, timeout)?;
    let value = server.mutation(
        "thread/queue/add",
        serde_json::json!({"threadId":thread,"clientUserMessageId":message_id,
        "input":[{"type":"text","text":text,"text_elements":[]}]}),
    )?;
    server.finish();
    if value["queuedSubmission"].is_object() {
        Ok(())
    } else {
        Err(Failure::AcceptanceUncertain)
    }
}
