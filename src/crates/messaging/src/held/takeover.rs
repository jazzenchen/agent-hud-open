//! A held message whose session another program has, or had: where the
//! person lets go of it, and the click that takes a free one over into
//! Agent HUD, which the host does (`HeldStep::Take`), after which the
//! message can be sent.
use super::super::*;
use super::*;
use agent_hud_platform::delivery::{Hold, Takeover};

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
        let takeover = self
            .drivers
            .takeover(provider, &row.message.to.session_id)?;
        match takeover.hold {
            // Agent HUD has it already, or what has it takes messages: the
            // message goes the usual way.
            ref hold if hold.taken() => None,
            // Free, and sent as it is: nothing to take.
            Hold::Free if sendable => None,
            _ if sendable && !takeover.takes => None,
            _ => Some(takeover),
        }
    }

    /// The person's click on "Take over" for `row`'s session, which the host
    /// takes. The message stays, to be sent.
    pub(super) fn held_session(&self, row: &Held, language: Language) -> Result<HeldStep> {
        let to = &row.message.to;
        let provider = Provider::parse(&to.client).ok_or_else(|| words::held_changed(language))?;
        Ok(HeldStep::Take(SessionTarget {
            provider,
            session_id: to.session_id.clone(),
            thread_id: None,
            parent_id: None,
        }))
    }
}
