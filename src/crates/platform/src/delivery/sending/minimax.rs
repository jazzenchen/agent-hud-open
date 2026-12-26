//! Manual continuation through the installed MiniMax Code ACP server.
use super::*;

impl LocalClients {
    /// The manual route does not use the generic ACP wake queue's state.
    pub fn minimax_message_pending(&self, session: &str) -> bool {
        self.acp
            .as_ref()
            .is_some_and(|acp| acp.running(Provider::MiniMaxCode, session))
    }

    pub(super) fn send_to_minimax(&self, request: &SendRequest, by: By) -> Result<()> {
        use crate::acp::AcpError;
        let unsupported = || {
            Failure::Unsupported(
                "MiniMax Code only takes manual messages into an idle existing session".into(),
            )
        };
        if by != By::Here
            || request.operation != Operation::Enqueue
            || request.model.is_some()
            || request.sets_session()
            || !request.images.is_empty()
        {
            return Err(unsupported());
        }
        let acp = self.acp.as_ref().ok_or_else(unsupported)?;
        match acp.send_minimax(&request.session_id, &request.text) {
            Ok(()) => Ok(()),
            Err(AcpError::Uncertain(_)) => Err(Failure::AcceptanceUncertain),
            Err(AcpError::Unsupported(why) | AcpError::Old(why)) => Err(Failure::Unsupported(why)),
            Err(AcpError::InUse(_)) => {
                Err(Failure::Unavailable(crate::delivery::acp::IN_USE.into()))
            }
            Err(AcpError::SignedOut(why) | AcpError::Failed(why)) => Err(Failure::Unavailable(why)),
        }
    }
}
