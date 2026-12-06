//! A message into a turn in progress of a session Agent HUD started over
//! ACP: a second prompt, which the server goes on with in place of the
//! first (`agy acp`, macOS, 2026-12-06). Only into a turn Agent HUD sent.
use super::AcpDriver;
use crate::acp::AcpError;
use crate::delivery::*;

pub(super) fn second_prompt(
    acp: &AcpDriver,
    request: &SendRequest,
    name: &str,
    receipt: &Receipt,
) -> Result<Receipt> {
    if !acp.running(request.provider, &request.session_id) {
        let none = format!("No turn Agent HUD sent runs in this {name} session.");
        return Err(Failure::Rejected(none));
    }
    match acp.steer(request.provider, &request.session_id, &request.text) {
        Ok(()) => Ok(Receipt {
            state: DeliveryState::Steered,
            reason: None,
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
