//! Taking back a message that waits in a channel, so it can be sent again,
//! or never: see `claude_plugin::take_back` for what proves it.
use super::journal::{read_attempt, write_attempt};
use super::*;
pub use crate::claude_plugin::TakenBack;
use std::sync::PoisonError;

impl LocalClients {
    /// Takes back the message `request_id` left for `session_id`. `Yes` is
    /// the only answer after which the same words may be sent again: nothing
    /// took them, and nothing can any more. Its receipt then says cancelled.
    /// A receipt's own `Expired` is no such proof: it says so as well of a
    /// message taken while the app was closed, whose file went since.
    pub fn take_back(
        &self,
        provider: Provider,
        session_id: &str,
        request_id: &str,
        now: SystemTime,
    ) -> Result<TakenBack> {
        if !(valid_name(session_id) || valid_session_id(provider, session_id))
            || !valid_name(request_id)
        {
            return Err(Failure::InvalidInput("identity".into()));
        }
        let gate = self.gate(provider, session_id);
        let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
        let file = self.attempt_path(provider, session_id, request_id);
        let attempt = read_attempt(&file)?;
        // It waits here for a turn's end, and no client has it yet.
        if let Some(mut attempt) = attempt.clone().filter(|_| self.withdraw_waiting(&file)) {
            attempt.receipt.state = DeliveryState::Cancelled;
            attempt.receipt.reason = None;
            write_attempt(&file, &attempt, false)?;
            return Ok(TakenBack::Yes);
        }
        if !provider.queues_in_channel() {
            return Err(Failure::Unsupported(
                "The client's own queue has the message; it cannot be taken back".into(),
            ));
        }
        // Agent HUD handed it over itself and cannot say how that went.
        if attempt.as_ref().is_some_and(|attempt| attempt.settled) {
            return Ok(TakenBack::Unknown);
        }
        let taken = match provider {
            Provider::Claude => ClaudeChannel::new(self.paths.claude_channel.clone())
                .take_back(session_id, request_id, false, now)?,
            Provider::DeepSeek => self.deepseek()?.take_back(session_id, request_id, now)?,
            _ => {
                let key = hook_session_key(provider, session_id)
                    .ok_or_else(|| Failure::InvalidInput("identity".into()))?;
                self.hook_channel().take_back(&key, request_id, true, now)?
            }
        };
        if let (TakenBack::Yes, Some(mut attempt)) = (&taken, attempt) {
            attempt.receipt.state = DeliveryState::Cancelled;
            attempt.receipt.reason = None;
            write_attempt(&file, &attempt, false)?;
        }
        Ok(taken)
    }
}
