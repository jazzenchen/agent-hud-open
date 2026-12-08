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
    /// has loaded, whose next turn takes them; a permission mode where it is
    /// reached through its client's ACP server. Nothing where Agent HUD has
    /// closed messages to it.
    pub fn message_choices(&self, provider: Provider, session: &str, by: By) -> MessageChoices {
        let asked = Asked {
            by,
            agent: Some(provider.as_str()),
        };
        let closed = closed(self.access, provider, Use::Messages, asked).is_some();
        if closed {
            return MessageChoices::default();
        }
        // A session reached through its client's ACP server takes words, and
        // a permission mode the next words set first (`acp::AcpDriver`).
        if self.to_server(provider, session) {
            return MessageChoices {
                permission: true,
                ..MessageChoices::default()
            };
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
}
