//! A message into a turn in progress of a session Agent HUD started over
//! ACP: a second prompt, which the server goes on with in place of the
//! first (`agy acp`, macOS, 2026-12-06). Only into a turn Agent HUD sent.
use super::{no_command, AcpDriver};
use crate::acp::AcpError;
use crate::delivery::*;

pub(super) fn second_prompt(
    acp: &AcpDriver,
    request: &SendRequest,
    name: &str,
    receipt: &Receipt,
) -> Result<Receipt> {
    if !acp.running(request.provider, &request.session_id) {
        let none = format!("{NO_TURN_TO_STEER} in this {name} session.");
        return Err(Failure::Rejected(none));
    }
    match acp.steer(
        request.provider,
        &request.session_id,
        &request.text,
        request.expected_turn_id.as_deref(),
    ) {
        Ok(()) => Ok(Receipt {
            state: DeliveryState::Steered,
            reason: None,
            channel: Some(agent_hud_agents::brand::Means::Acp),
            ..receipt.clone()
        }),
        Err(AcpError::Uncertain(_)) => Err(Failure::AcceptanceUncertain),
        Err(AcpError::Unsupported(words) | AcpError::Old(words)) => {
            Err(Failure::Unsupported(words))
        }
        Err(AcpError::InUse(words) | AcpError::Failed(words) | AcpError::SignedOut(words)) => {
            Err(Failure::Unavailable(words))
        }
    }
}

impl AcpDriver {
    /// `text` into the turn Agent HUD sent that runs in the HUD's session
    /// `session`, as a second prompt.
    pub(crate) fn steer(
        &self,
        provider: Provider,
        session: &str,
        text: &str,
        expected: Option<&str>,
    ) -> std::result::Result<(), AcpError> {
        let (acp, command) = self.installed(provider)?;
        no_command(text)?;
        let session = (acp.server_session)(session);
        let expected = expected.filter(|_| provider == Provider::Grok);
        let sent = self.acp.steer(&command, session, text, expected);
        sent.map_err(|error| self.told(provider, error))
    }
}
