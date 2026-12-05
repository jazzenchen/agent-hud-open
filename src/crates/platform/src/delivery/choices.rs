//! What a message into one session may name besides its words.
use super::*;
use std::sync::PoisonError;

/// What a message into one session may name besides its words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageChoices {
    pub model: bool,
    pub reasoning_effort: bool,
    pub permission: bool,
}

impl LocalClients {
    /// What a message into `session` may name now: a model where its client
    /// takes one with each message (`models::per_message`); a model,
    /// thinking and permission level where it is a Codex thread a terminal
    /// has loaded, whose next turn takes them. Nothing where Agent HUD has
    /// closed messages to it, or sends words alone (`to_started_alone`).
    pub fn message_choices(&self, provider: Provider, session: &str, by: By) -> MessageChoices {
        let asked = Asked {
            by,
            agent: Some(provider.as_str()),
        };
        let closed = closed(self.access, provider, Use::Messages, asked).is_some();
        if closed || self.to_server(provider, session) {
            return MessageChoices::default();
        }
        if provider == Provider::Codex {
            let thread = self
                .targets
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .find(|target| target.provider == provider && target.session_id == session)
                .and_then(|target| target.thread_id.clone());
            let all = thread
                .is_some_and(|thread| self.codex.takes_choices(&self.paths.codex_data, &thread));
            return MessageChoices {
                model: all,
                reasoning_effort: all,
                permission: all,
            };
        }
        MessageChoices {
            model: models::per_message(provider),
            ..MessageChoices::default()
        }
    }

    /// Asks the provider table how `request`, which delivery just sent,
    /// would have gone, and keeps the answer where it differs.
    pub(super) fn check_route(&self, request: &SendRequest) {
        let own = self.to_server(request.provider, &request.session_id);
        let access = self.access;
        let allowed =
            |route: &agent_hud_agents::access::Route| access.routes(route.agent).contains(&route);
        let found = super::route_check::compare(request, own, &allowed, crate::os::OS);
        super::route_check::note(found);
    }
}
