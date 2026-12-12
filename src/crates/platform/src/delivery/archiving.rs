//! Passing on to a client that the person archived one of its sessions in
//! Agent HUD, or restored it. Only a client with a documented way takes it:
//! Codex through its app-server, DeepSeek Harness through Agent HUD's plugin,
//! Kimi Code through its KAP server. The Claude app, Claude Code and the
//! others have none, so their sessions are archived in Agent HUD alone.
//! Nothing is stopped or deleted for it, in any client.
use super::{kap, LocalClients, Provider};

/// What came of telling a session's client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Passed {
    Done,
    /// The client has the session in use, or does not run: ask it again.
    Later,
    /// The client knows no such session, or cannot archive one.
    Refused,
}

impl LocalClients {
    /// Whether `provider` archives a session of its own when Agent HUD asks,
    /// now or once it runs again.
    pub fn archives(&self, provider: Provider) -> bool {
        match provider {
            Provider::Codex => self.codex.archives(),
            Provider::DeepSeek => self.deepseek().is_ok_and(|channel| channel.archives()),
            Provider::Kimi => self
                .kap
                .as_ref()
                .is_some_and(|kap| kap.off() != Some(kap::KapOff::Route)),
            _ => false,
        }
    }

    /// Tells `provider` to archive `sessions`, or to restore them: what came
    /// of each, in their order. It may take seconds.
    pub fn pass_archived(
        &self,
        provider: Provider,
        sessions: &[String],
        archived: bool,
    ) -> Vec<Passed> {
        let refused = || vec![Passed::Refused; sessions.len()];
        if sessions.is_empty() || !self.archives(provider) {
            return refused();
        }
        match provider {
            Provider::Codex => {
                let data = &self.paths.codex_data;
                self.codex.archive(data, sessions, archived, self.timeout)
            }
            Provider::DeepSeek => self.deepseek().map_or_else(
                |_| refused(),
                |channel| channel.pass_archived(sessions, archived),
            ),
            Provider::Kimi => self
                .kap
                .as_ref()
                .map_or_else(refused, |kap| kap.pass_archived(sessions, archived)),
            _ => refused(),
        }
    }
}

#[cfg(test)]
mod tests;
