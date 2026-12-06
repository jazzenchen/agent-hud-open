//! What agent messages read of the app: what its last pass published, and
//! its queries, under the application's lock only while each runs.
use super::AgentMessages;
use agent_hud_messaging::{QUERY_BUSY, QUERY_WAIT_MS};
use serde_json::Value;
use std::{
    sync::{Arc, PoisonError},
    time::{Duration, Instant},
};

impl AgentMessages {
    /// How things stand with `client`'s ACP server, where Agent HUD drives
    /// one for it, for Settings.
    pub(crate) fn acp_status(
        &self,
        client: &str,
    ) -> Option<agent_hud_runtime::delivery::acp::AcpStatus> {
        let provider = agent_hud_runtime::delivery::Provider::parse(client)?;
        self.clients.acp_status(provider)
    }

    /// Whether Codex's shared CLI daemon answers here; none where Codex has
    /// none on this system.
    pub(crate) fn codex_daemon(&self) -> Option<bool> {
        self.clients.codex_daemon()
    }

    /// Starts Codex's shared CLI daemon with `executable`, as the person
    /// asked in Settings.
    pub(crate) fn start_codex_daemon(&self, executable: &std::path::Path) -> Result<(), String> {
        self.clients.start_codex_daemon(executable)
    }

    /// What the last pass published: never behind a pass under way.
    pub(super) fn snapshot(&self) -> Result<Arc<Value>, String> {
        if self.backend.strong_count() == 0 {
            return Err("The application is stopping".into());
        }
        self.published
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| "Application data is loading".into())
    }

    pub(super) fn query(&self) -> impl Fn(&str, Value) -> Result<Value, String> {
        self.query_until(None)
    }

    /// The app's queries (`session_detail` pages), each under the
    /// application's lock only while it runs. A query that names its
    /// `QUERY_WAIT_MS` waits for that lock only that long, and answers
    /// `QUERY_BUSY` when a collection pass still holds it; one that names
    /// none waits until `deadline`, or as long as it takes without one.
    pub(super) fn query_until(
        &self,
        deadline: Option<Instant>,
    ) -> impl Fn(&str, Value) -> Result<Value, String> {
        let backend = self.backend.clone();
        move |method, mut params| {
            let wait = params
                .as_object_mut()
                .and_then(|params| params.remove(QUERY_WAIT_MS))
                .map(|wait| Duration::from_millis(wait.as_u64().unwrap_or(0)))
                .or_else(|| {
                    deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()))
                });
            let backend = backend.upgrade().ok_or("The application is stopping")?;
            let mut backend = match wait {
                Some(wait) => backend.lock_within(wait).ok_or(QUERY_BUSY)?,
                None => backend.lock().unwrap_or_else(PoisonError::into_inner),
            };
            backend.runtime.local_query(method, params)
        }
    }
}
