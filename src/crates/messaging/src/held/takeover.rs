//! A held message whose session another program has, or had: where the
//! person lets go of it, and the click that takes a free one over into
//! Agent HUD (`SessionStarts::take_over`), after which the message can be
//! sent. Agent HUD never ends another program's process to take it.
use super::super::*;
use super::*;
use agent_hud_platform::delivery::{Hold, Holder, Takeover};

impl Messaging {
    /// Where `row`'s session stands for a takeover, for a message nothing
    /// else would send: none for one that can be sent now or that no longer
    /// waits, and for a client whose sessions are not taken over. It looks
    /// at processes and lock files, so it is asked as the bubble is shown.
    pub(super) fn held_takeover(&self, row: &Held, sendable: bool) -> Option<Takeover> {
        // A takeover helps only a message that could go in afterwards: none
        // while agents' messages are off, or that may have gone in already.
        if !matches!(row.stage, Stage::Parked | Stage::Queued)
            || !self.preferences.enabled
            || self.doubtful(row)
        {
            return None;
        }
        let provider = Provider::parse(&row.message.to.client)?;
        let takeover = self.starts.takeover(provider, &row.message.to.session_id)?;
        match takeover.hold {
            // Agent HUD has it already, or a background job of Claude Code's,
            // which takes messages: the message goes the usual way.
            Hold::Ours
            | Hold::Held {
                holder: Holder::ClaudeBackground,
                ..
            } => None,
            // Free, and sent as it is: nothing to take.
            Hold::Free if sendable => None,
            _ => Some(takeover),
        }
    }

    /// The person's click on "Take over" for `row`'s session: taken only
    /// while no other program has it. The message stays, to be sent.
    pub(super) fn take_over_held(&mut self, row: &Held, host: &Host<'_>) -> Result<HeldStep> {
        let language = language(host.snapshot);
        let to = &row.message.to;
        let provider = Provider::parse(&to.client).ok_or_else(|| words::held_changed(language))?;
        let extras = self.live_extras(host);
        let folder = find_in_any(host.snapshot, &extras, &to.client, &to.session_id)
            .and_then(|session| session["cwd"].as_str())
            .map(std::path::PathBuf::from)
            .ok_or_else(|| words::takeover_failed(language))?;
        match self.starts.take_over(provider, &to.session_id, &folder) {
            Ok(_) => Ok(HeldStep::Done),
            Err(why) => {
                eprintln!(
                    "Agent HUD takeover of {} {}: {why}",
                    to.client, to.session_id
                );
                Err(words::takeover_failed(language))
            }
        }
    }
}
