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
        let agy = client == "antigravity" && self.clients.antigravity_out_of_reach(id);
        agy.then(|| words::antigravity_command_line(language))
    }

    /// Whether `client` takes a message into a turn in progress of session
    /// `id` at all (`Provider::takes_steer`). A session of Agent HUD's own
    /// agy server takes none yet (`antigravity::brand`).
    pub(crate) fn takes_steer(&self, client: &str, id: &str) -> bool {
        let own_agy = client == "antigravity" && self.clients.to_server(Provider::Antigravity, id);
        !own_agy && Provider::parse(client).is_some_and(Provider::takes_steer)
    }
}
