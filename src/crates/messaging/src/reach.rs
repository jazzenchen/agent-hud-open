//! What a session can never take, and what a client takes into a turn in
//! progress at all: asked before a message is sent or kept.
use super::*;

impl Messaging {
    /// Why nothing ever goes to session `id` of `client`: a client Agent
    /// HUD sends nothing to, or a conversation of agy's own that it did
    /// not start. Such a message is refused, and not kept for the person.
    pub(crate) fn never_reached(
        &self,
        client: &str,
        id: &str,
        language: Language,
    ) -> Option<String> {
        if Provider::parse(client).is_none() {
            return Some(words::other_client(language));
        }
        let agy = client == "antigravity" && self.clients.antigravity_out_of_reach(id, By::Agent);
        agy.then(|| words::antigravity_command_line(language))
    }

    /// Whether `client` takes a message into a turn in progress at all
    /// (`Provider::takes_steer`).
    pub(crate) fn takes_steer(&self, client: &str, _id: &str) -> bool {
        Provider::parse(client).is_some_and(Provider::takes_steer)
    }

    /// What a queued message says of itself where nothing but its session's
    /// own stop hook takes it: that it waits for a turn of that session to
    /// end. The sender is told so with every such message, and not only for
    /// an idle session: a session can look as if a turn ran when its client
    /// ended that turn with no hook (Qoder, a turn that failed before the
    /// model, 2026-12-06), and the message then waits with nobody to take
    /// it. None where a hook waits in the session, an observer has it, or
    /// Agent HUD wakes the client's idle sessions itself.
    pub(crate) fn waits_for_its_hook(
        &self,
        message: &Message,
        language: Language,
    ) -> Option<String> {
        let provider = Provider::parse(&message.to.client)?;
        // Not a client whose idle sessions Agent HUD wakes itself (Kimi).
        let by_stop_hook = provider.uses_hook_channel()
            && !provider.uses_observer()
            && !self.clients.wakes_idle_now(provider);
        let taken_now = self.clients.hook_waiting(provider, &message.to.session_id);
        (message.state == "queued" && by_stop_hook && !taken_now)
            .then(|| words::hook_running(language))
    }
}
