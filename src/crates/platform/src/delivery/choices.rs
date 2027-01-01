//! What a message into one session may name besides its words.
use super::*;
use agent_hud_agents::brand::{Can, Means, OptionKind, Way};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageChoices {
    pub model: bool,
    pub reasoning_effort: bool,
    pub permission: bool,
}

impl MessageChoices {
    pub(super) fn for_way(way: &Way) -> Self {
        Self {
            model: way.can(Can::Model),
            reasoning_effort: way.options.contains(&OptionKind::Effort),
            permission: way.options.contains(&OptionKind::Permission),
        }
    }

    pub(super) fn allows(self, request: &SendRequest) -> bool {
        (request.model.is_none() || self.model)
            && (request.reasoning_effort.is_none() || self.reasoning_effort)
            && (request.permission.is_none() || self.permission)
    }
}

impl LocalClients {
    pub(super) fn conversation_way(
        &self,
        provider: Provider,
        session: &str,
        by: By,
    ) -> Option<&'static Way> {
        let (_, way) = self
            .route(provider, session, false)
            .pick(self.access, by, Operation::Automatic, false)
            .took?;
        Some(way)
    }

    /// Runtime negotiation may narrow the options of the selected way.
    pub fn message_choices(&self, provider: Provider, session: &str, by: By) -> MessageChoices {
        let Some(way) = self.conversation_way(provider, session, by) else {
            return MessageChoices::default();
        };
        let mut choices = MessageChoices::for_way(way);
        let model_provider = if way.means == Means::AgentHost {
            Provider::Grok
        } else {
            provider
        };
        let models = self
            .access
            .closed(model_provider.as_str(), Use::Models, by)
            .is_none()
            && match (provider, way.means) {
                (Provider::Claude, Means::Plugin) => {
                    crate::claude_plugin::ClaudeChannel::new(self.paths.claude_channel.clone())
                        .channel_version(session)
                        >= Some(slash::SWITCHES_VERSION)
                }
                (Provider::DeepSeek, Means::Plugin) => self
                    .deepseek
                    .as_ref()
                    .is_some_and(|c| c.takes_model(session)),
                _ => true,
            };
        choices.model &= models;
        choices.reasoning_effort &= models;
        choices
    }
}
