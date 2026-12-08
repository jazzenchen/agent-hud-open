//! A stop for a DeepSeek Harness session's turn in progress: left for Agent
//! HUD's plugin, which ends the turn through Harness's own `cancel` (what
//! Harness's stop button does; messages queued after it stay queued), and
//! waited for, so the send knows the turn it stopped or why it was refused.
use super::*;
use crate::deepseek_plugin::STEER_LIFETIME;

/// The plugin's channel version that takes a stop.
const STOP_VERSION: u64 = 5;
const OLD_STOP_PLUGIN: &str = "DeepSeek Harness runs an older Agent HUD plugin that cannot stop a turn; restart DeepSeek Harness to load the new one";
/// Past a stop's lifetime, how long its plugin's last look may take.
const STOP_SLACK: Duration = Duration::from_secs(2);
const STOP_NOT_TAKEN: &str =
    "DeepSeek Harness's plugin did not take the stop in time, so the turn was not stopped";

impl DeepSeekChannel {
    /// Whether the plugin `session` last checked in from is new enough to
    /// take a stop.
    pub(crate) fn takes_stop(&self, session: &str) -> bool {
        self.0.channel_version(bare(session)) >= STOP_VERSION
    }
    /// A stop names no model, and needs a plugin new enough to take it. It
    /// may name the turn it is for (the send box names the one it saw); the
    /// plugin then stops only that one, or else the one in progress.
    pub(super) fn check_stop(&self, request: &SendRequest) -> Result<()> {
        if request
            .expected_turn_id
            .as_deref()
            .is_some_and(|turn| turn.trim().is_empty())
        {
            return Err(Failure::InvalidInput("expectedTurnId".into()));
        }
        if request.model.is_some() {
            return Err(Failure::Unsupported("A stop names no model".into()));
        }
        if !self.takes_stop(&request.session_id) {
            return Err(Failure::Unsupported(OLD_STOP_PLUGIN.into()));
        }
        Ok(())
    }
    /// Leaves the stop and waits for the plugin: `Interrupted` with the turn
    /// it stopped (none when the session waited on an approval or a question
    /// and named no turn), or its refusal. One the plugin took but did not
    /// answer in time may still stop the turn: uncertain.
    pub(super) fn stop(
        &self,
        session: &str,
        request: &str,
        turn: Option<&str>,
        now: SystemTime,
    ) -> Result<(DeliveryState, Option<String>)> {
        self.0
            .leave_stop(session, request, turn, now)
            .map_err(failure)?;
        let deadline = Instant::now() + STEER_LIFETIME + STOP_SLACK;
        loop {
            let outcome = self.0.outcome(session, request).map_err(failure)?;
            let outcome = outcome.unwrap_or_default();
            if let Some(reason) = outcome["refused"].as_str() {
                return Err(Failure::Rejected(reason.into()));
            }
            if outcome.get("stoppedAt").is_some() {
                let turn = outcome["stopped"].as_str().map(str::to_owned);
                return Ok((DeliveryState::Interrupted, turn));
            }
            if outcome.get("expiredAt").is_some() || outcome.get("cancelledAt").is_some() {
                return Err(Failure::Rejected(STOP_NOT_TAKEN.into()));
            }
            if Instant::now() >= deadline {
                return Err(if outcome.get("takenAt").is_some() {
                    Failure::AcceptanceUncertain
                } else {
                    Failure::Rejected(STOP_NOT_TAKEN.into())
                });
            }
            std::thread::sleep(POLL);
        }
    }
}
