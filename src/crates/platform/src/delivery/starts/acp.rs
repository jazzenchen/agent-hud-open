//! A client driven through its ACP server (`delivery::acp`) starts a session
//! through it: the receipt carries the new session's id once the client took
//! its first prompt, and that turn runs on in the server.
use super::*;
use crate::acp::AcpError;
use crate::delivery::acp::{name, AcpDriver};

impl SessionStarts {
    /// The clients driven through their ACP servers, by the driver sends use
    /// (`LocalClients::acp`).
    pub fn with_acp(mut self, acp: Option<AcpDriver>) -> Self {
        self.acp = acp;
        self
    }
    /// Whether a session of `provider` can start over ACP now: its command
    /// line and Agent HUD's ACP helper are there.
    pub(super) fn starts_over_acp(&self, provider: Provider) -> bool {
        self.acp.as_ref().is_some_and(|acp| acp.ready(provider))
    }
    pub(super) fn start_over_acp(
        &self,
        folder: &Path,
        request: &StartRequest,
    ) -> Result<StartReceipt> {
        let provider = request.provider;
        let acp = self.acp.as_ref().ok_or_else(|| {
            Failure::Unavailable(format!("Agent HUD does not drive {} here", name(provider)))
        })?;
        let session = acp
            .start(provider, folder, &request.text)
            .map_err(|error| match error {
                AcpError::Unsupported(reason) => Failure::Unsupported(reason),
                AcpError::InUse(reason) | AcpError::Failed(reason) => Failure::Unavailable(reason),
                // A session may have started with the words.
                AcpError::Uncertain(_) => Failure::AcceptanceUncertain,
            })?;
        Ok(StartReceipt {
            provider,
            request_id: request.request_id.clone(),
            session_id: Some(session),
            thread_id: None,
            state: "started".into(),
            reason: None,
            job_id: None,
            handoff_pending: false,
        })
    }
}
