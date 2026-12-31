//! Which sessions go to a client's ACP server while its local service is
//! open too: both of Antigravity's routes on.
use crate::delivery::*;

impl LocalClients {
    pub(in crate::delivery) fn server_ready(&self, provider: Provider) -> bool {
        closed_entirely(self.access, provider, Use::CommandLine).is_none()
            && self.acp.as_ref().is_some_and(|acp| acp.ready(provider))
    }

    /// Whether `session` is one Agent HUD started with `provider`'s ACP
    /// server, which can take a message now, while the client's local
    /// service is open too (both of Antigravity's routes on). Such a session
    /// goes to the server it was started with, which is the only program
    /// that has it. External CLI sessions are routed separately.
    pub fn started_here(&self, provider: Provider, session: &str) -> bool {
        !provider.over_acp()
            && !self.to_started_alone(provider)
            && closed_entirely(self.access, provider, Use::CommandLine).is_none()
            && self
                .acp
                .as_ref()
                .is_some_and(|acp| acp.is_own(provider, session))
    }

    /// Whether a message to `session` goes to `provider`'s ACP server: on
    /// its route alone, a managed start or a CLI-only conversation.
    pub fn to_server(&self, provider: Provider, session: &str) -> bool {
        !(provider == Provider::Antigravity && self.gemini_antigravity(session))
            && (self.to_started_alone(provider)
                || self.started_here(provider, session)
                || (provider == Provider::Antigravity
                    && self.external_cli(session)
                    && closed_entirely(self.access, provider, Use::CommandLine).is_none()))
    }
}
