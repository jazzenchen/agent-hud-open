//! Passing on to a client that the person archived one of its sessions in
//! Agent HUD, or restored it. Only a client with a documented way takes it:
//! Codex through its app-server, DeepSeek Harness through Agent HUD's plugin,
//! Kimi Code through its KAP server. The Claude app, Claude Code and the
//! others have none, so their sessions are archived in Agent HUD alone.
//! Nothing is stopped or deleted for it, in any client.
use super::{kap, LocalClients, Provider};

/// Whether a client archives one of its sessions along with Agent HUD, as
/// the windows, the cards and the agent tool say before anything is
/// archived: they read it here, where the telling itself is decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Along {
    Yes,
    /// Once the client runs again.
    WhenRunning,
    /// Once the client lets go of this session (`along_session`).
    WhenFree,
    /// Not before Agent HUD's plugin is in the client.
    NeedsPlugin,
    /// Never: the client has no way in for it.
    No,
}

impl Along {
    /// Whether the client is told, now or later.
    pub fn told(self) -> bool {
        matches!(self, Self::Yes | Self::WhenRunning | Self::WhenFree)
    }
}

/// What came of telling a session's client. Every answer but `Done` and
/// `Refused` has it asked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Passed {
    Done,
    /// The client has the session in use.
    InUse,
    NotRunning,
    /// It did not answer.
    Later,
    /// The client knows no such session, or cannot archive one.
    Refused,
}

impl LocalClients {
    /// Whether `provider` archives a session of its own along with Agent HUD.
    pub fn along(&self, provider: Provider) -> Along {
        if !provider.sessions().is_some_and(|s| s.archive.takes()) {
            return Along::No;
        }
        match provider {
            Provider::Codex if self.codex.archives() => Along::Yes,
            Provider::DeepSeek => self
                .deepseek()
                .map_or(Along::NeedsPlugin, |channel| channel.archives_along()),
            Provider::Kimi => match self.kap.as_ref().map(kap::KapDriver::off) {
                Some(None) => Along::Yes,
                Some(Some(kap::KapOff::NotRunning)) => Along::WhenRunning,
                Some(Some(kap::KapOff::Route)) | None => Along::No,
            },
            _ => Along::No,
        }
    }

    /// The same for one session, which its client may have in use now.
    pub fn along_session(&self, provider: Provider, session: &str) -> Along {
        match self.along(provider) {
            Along::Yes
                if provider == Provider::Codex
                    && super::codex_thread_open(&self.paths.codex_data, session) =>
            {
                Along::WhenFree
            }
            along => along,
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
        if sessions.is_empty() || !self.along(provider).told() {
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
