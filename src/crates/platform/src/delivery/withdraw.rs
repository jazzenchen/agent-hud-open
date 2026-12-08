//! Withdrawing a message by its request identity, where its client still
//! has it waiting.
use super::journal::{read_attempt, write_attempt};
use super::*;
use std::sync::PoisonError;

impl LocalClients {
    pub fn cancel(
        &self,
        provider: Provider,
        session_id: &str,
        request_id: &str,
    ) -> Result<Receipt> {
        if !(valid_name(session_id) || valid_session_id(provider, session_id))
            || !valid_name(request_id)
        {
            return Err(Failure::InvalidInput("identity".into()));
        }
        let gate = self.gate(provider, session_id);
        let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
        let file = self.attempt_path(provider, session_id, request_id);
        let mut attempt =
            read_attempt(&file)?.ok_or_else(|| Failure::Unavailable("Unknown request".into()))?;
        if let Some(state) = self.cancel_hook_steer(&attempt.receipt) {
            attempt.receipt.state = state?;
            write_attempt(&file, &attempt, false)?;
            return Ok(attempt.receipt);
        }
        attempt.receipt.state = match provider {
            Provider::Claude => ClaudeChannel::new(self.paths.claude_channel.clone())
                .cancel(session_id, request_id)?,
            Provider::DeepSeek => self.deepseek()?.cancel(session_id, request_id)?,
            Provider::Cursor
            | Provider::Trae
            | Provider::WorkBuddy
            | Provider::ZCode
            | Provider::Qoder
            | Provider::Kimi
            | Provider::Pi
            | Provider::OpenCode => {
                let key = hook_session_key(provider, session_id)
                    .ok_or_else(|| Failure::InvalidInput("identity".into()))?;
                self.hook_channel().cancel(&key, request_id)?
            }
            Provider::Codex | Provider::Antigravity => {
                return Err(Failure::Unsupported("Accepted Codex input cannot be withdrawn; interrupt its exact current turn with a new request identity".into()));
            }
        };
        write_attempt(&file, &attempt, false)?;
        Ok(attempt.receipt)
    }
}
