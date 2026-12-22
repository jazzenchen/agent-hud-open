//! What a message into one session may name besides its words.
use super::*;
use agent_hud_agents::brand::{by_id, Can, Kind, OptionKind, Way};

/// What a message into one session may name besides its words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageChoices {
    pub model: bool,
    pub reasoning_effort: bool,
    pub permission: bool,
}

impl MessageChoices {
    fn for_way(way: &Way) -> Self {
        Self {
            model: way.can(Can::Model),
            reasoning_effort: way.options.contains(&OptionKind::Effort),
            permission: way.options.contains(&OptionKind::Permission),
        }
    }
}

impl LocalClients {
    pub(super) fn conversation_way(
        &self,
        provider: Provider,
        session: &str,
    ) -> Option<&'static Way> {
        let owned = match provider {
            Provider::Claude => self.claude_sessions.owns(session),
            Provider::Codex => self.taken_over(provider, session),
            _ => return None,
        };
        // Both external engines share the plugin (Claude) or queue (Codex).
        // Managed writers always belong to the CLI.
        by_id(provider.as_str())?.conversation(Kind::Cli, owned)
    }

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
        if let Some(way) = self.conversation_way(provider, session) {
            if provider == Provider::Claude && way.means == agent_hud_agents::brand::Means::Plugin {
                let channel =
                    crate::claude_plugin::ClaudeChannel::new(self.paths.claude_channel.clone());
                if channel.channel_version(session) < Some(slash::SWITCHES_VERSION) {
                    return MessageChoices::default();
                }
            }
            return MessageChoices::for_way(way);
        }
        MessageChoices {
            model: models::per_message(provider),
            ..MessageChoices::default()
        }
    }
}
