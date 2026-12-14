//! The steers Agent HUD makes itself, of a message the agent left queued.
use super::*;

impl Messaging {
    /// Whether Agent HUD steers a message the agent left queued, to
    /// `client`'s session `to` (`target`), into the turn in progress.
    ///
    /// A reply whose parent's sender is still in the turn that sent the
    /// parent goes into that turn: the turn waits for it, and a queued reply
    /// would wait for the turn to end. Under "Steer into a running turn:
    /// always", every message goes into a turn, whatever the agent chose.
    /// Agent HUD decides both, not the agent, and only where the turn takes a
    /// steer now (`steerable`): a session whose plugin is older would turn it
    /// down, and the message is queued there as before.
    pub(crate) fn steers_itself(
        &self,
        client: &str,
        to: &str,
        target: &Value,
        replied: Option<&Message>,
        language: Language,
    ) -> bool {
        let wanted = self.preferences.steering == Steering::Always
            || replied.is_some_and(|parent| waits_for_reply(target, parent, client, to));
        wanted
            && self
                .steerable(client, to, target, &self.loaded(), language)
                .0
    }
}

/// Whether `target`, the sender of the message `parent` that a reply
/// answers, is still in the turn that sent it: running a turn that began no
/// later than the message went out.
fn waits_for_reply(target: &Value, parent: &Message, client: &str, to: &str) -> bool {
    same_identity((&parent.from.client, &parent.from.session_id), (client, to))
        && state(target) == "running"
        && target["liveFacts"]["turnStartedAt"]
            .as_str()
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .is_some_and(|began| began.timestamp_millis() <= parent.sent_at_ms)
}

impl Messaging {
    /// Refuses a steer of Codex session `to`: its turns are steered only in
    /// the program that has it open, and the sender is told which.
    /// A session whose last turn was stopped has none to steer, and may hold
    /// what is queued instead.
    pub(crate) fn codex_steer_refused(
        &self,
        to: &str,
        target: &Value,
        language: Language,
    ) -> Value {
        let holding = self.clients.codex_holding(to);
        let why = match (&holding, codex_stopped(target)) {
            (_, None) => words::steer_elsewhere(language, &holding),
            (delivery::Holding::Elsewhere(app), _) => {
                words::steer_codex_stopped(language, app.as_deref())
            }
            _ => words::steer_codex_stopped(language, None),
        };
        refused_as(&holding.turn_refused(), &why)
    }
}
