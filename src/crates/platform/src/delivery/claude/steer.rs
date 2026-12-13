//! A steer into a Claude Code session's turn in progress: left for Agent
//! HUD's plugin, which hands it to Claude Code for that turn. Claude Code
//! takes it in after the tool calls under way, so a steer may wait long after
//! it was handed over: its receipt says taken until then, and is read again
//! for how it went (`journal`). One handed over as the turn gave its last
//! answer begins the next turn instead; one whose turn is stopped first is
//! dropped, and reads refused.
use super::super::steer::{answered, Steer};
use super::*;

const OLD_PLUGIN: &str = "This session takes no words into a turn in progress: its Agent HUD plugin or its Claude Code is older. Start a new session, or run /reload-plugins in Claude";
const NOT_TAKEN: &str = "Claude's plugin did not take the steer in time, so nothing was sent";

impl ClaudeChannel {
    /// Whether the plugin in `session` puts words into its turn in progress.
    pub(crate) fn takes_steer(&self, session: &str) -> bool {
        self.0.takes_steer(session)
    }
    /// A steer names no turn ahead (the plugin finds the one in progress),
    /// and nothing that runs before a turn: no model, no thinking level and
    /// no slash command.
    pub(super) fn check_steer(&self, request: &SendRequest) -> Result<()> {
        if request.expected_turn_id.is_some() {
            return Err(Failure::Unsupported(
                "Claude's plugin steers into the turn in progress and takes no turn named ahead"
                    .into(),
            ));
        }
        if request.sets_session()
            || request.model.is_some()
            || slash::parse(&request.text).is_some()
        {
            return Err(Failure::Unsupported(
                "A steer goes into the turn in progress as it runs; send a model, a thinking level or a slash command with a queued message".into(),
            ));
        }
        if !self.takes_steer(&request.session_id) {
            return Err(Failure::Unsupported(OLD_PLUGIN.into()));
        }
        Ok(())
    }
    /// Leaves the steer and waits for the plugin to say where it is: the
    /// state, and the turn it went into, or while Claude Code still has it
    /// (`Taken`) the turn it is for.
    pub(super) fn steer(
        &self,
        request: &SendRequest,
        now: SystemTime,
    ) -> Result<(DeliveryState, Option<String>)> {
        let (session, id) = (&request.session_id, &request.request_id);
        let own = request.form == PromptForm::Own;
        self.0.leave_steer(session, id, &request.text, own, now)?;
        let read = || Ok(self.0.outcome(session, id)?);
        Ok(match answered(read, NOT_TAKEN)? {
            Steer::Into(turn) => (DeliveryState::Steered, Some(turn)),
            Steer::Began => (DeliveryState::Started, None),
            Steer::Handed(turn) => (DeliveryState::Taken, turn),
        })
    }
    /// The turn the steer `request` went into (`plugin::ClaudeChannel::steered_into`).
    pub(crate) fn steered_into(&self, session: &str, request: &str) -> Result<Option<String>> {
        Ok(self.0.steered_into(session, request)?)
    }
}
