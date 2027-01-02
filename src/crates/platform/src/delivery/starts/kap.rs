//! Kimi Code starts a session through its own KAP server (`delivery::kap`),
//! in the desktop app or `kimi web` the person runs: the receipt carries the
//! new session's id once Kimi took its first prompt, and that turn runs on
//! there, in the person's open window. It starts in Kimi's own model,
//! thinking level and permission mode.
use super::*;
use crate::delivery::kap::KapDriver;
use crate::kap::KapError;

impl SessionStarts {
    /// Kimi Code's KAP server, by the driver sends use (`LocalClients::kap`).
    /// Where it is set, Kimi is never started over ACP.
    pub fn with_kap(mut self, kap: Option<KapDriver>) -> Self {
        self.kap = kap;
        self
    }
    /// The driver, for a client started over KAP.
    pub(super) fn kap_drives(&self, provider: Provider) -> Option<&KapDriver> {
        self.kap.as_ref().filter(|_| provider.over_kap())
    }
    /// Whether a session of `provider` can start over KAP now: its route is
    /// on and a Kimi Code desktop app or `kimi web` runs.
    pub(super) fn starts_over_kap(&self, provider: Provider) -> bool {
        self.kap_drives(provider).is_some_and(KapDriver::ready)
    }
    pub(super) fn start_over_kap(
        &self,
        kap: &KapDriver,
        folder: &Path,
        request: &StartRequest,
    ) -> Result<StartReceipt> {
        if request.model.is_some()
            || request.reasoning_effort.is_some()
            || request.permission.is_some()
        {
            return Err(Failure::Unsupported(
                "Kimi Code starts a session in its own model, thinking level and permission mode"
                    .into(),
            ));
        }
        let session = kap
            .start(folder, &request.request_id, &request.text)
            .map_err(|error| match error {
                KapError::NotRunning => Failure::Unavailable(crate::kap::NOT_RUNNING.into()),
                KapError::InUse(reason) | KapError::Failed(reason) => Failure::Unavailable(reason),
                // A session may have started with the words.
                KapError::Uncertain(_) => Failure::AcceptanceUncertain,
            })?;
        Ok(StartReceipt {
            channel: Some(agent_hud_agents::brand::Means::Kap),
            code: None,
            words: None,
            provider: request.provider,
            request_id: request.request_id.clone(),
            session_id: Some(session),
            thread_id: None,
            turn_id: None,
            state: "started".into(),
            reason: None,
            job_id: None,
            handoff_pending: false,
            permission: None,
        })
    }
}
