//! What a message into one session may name besides its words.
use super::*;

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
    /// takes one with each message (`models::per_message`), and a thinking
    /// level too where Claude Code's plugin sets them first; a permission
    /// mode where it is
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
        // Claude Code's model and thinking level, set first by the
        // session's own `/model` and `/effort`, where its plugin runs them
        // (`slash`). Its permission mode has no such command: Shift+Tab in
        // Claude itself.
        if provider == Provider::Claude {
            if self.claude_sessions.owns(session) {
                return MessageChoices::default();
            }
            let channel =
                crate::claude_plugin::ClaudeChannel::new(self.paths.claude_channel.clone());
            let runs = channel.channel_version(session) >= Some(slash::SWITCHES_VERSION);
            return MessageChoices {
                model: runs,
                reasoning_effort: runs,
                ..MessageChoices::default()
            };
        }
        // A Codex thread Agent HUD took over runs each message in its own
        // `codex exec`, which takes all three (`codex::deliver_own`).
        if provider == Provider::Codex && self.taken_over(provider, session) {
            return MessageChoices {
                model: true,
                reasoning_effort: true,
                permission: true,
            };
        }
        MessageChoices {
            model: models::per_message(provider),
            ..MessageChoices::default()
        }
    }
}
