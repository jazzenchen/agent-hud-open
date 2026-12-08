//! What a person may do to a session's turn in progress from a page or a
//! phone: put words into it (steer) and stop it, by what its client takes
//! now. A Claude Code session takes neither from outside; Codex's desktop
//! app takes a steer but no stop.
use super::*;
use std::sync::PoisonError;

/// Whether a turn in progress takes a steer, and a stop, now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurnControls {
    pub steer: bool,
    pub stop: bool,
}

impl LocalClients {
    /// What session `session`'s turn in progress takes now. Asked only of a
    /// running session; a stop or steer is checked again when it comes.
    pub fn turn_controls(&self, provider: Provider, session: &str) -> TurnControls {
        match provider {
            Provider::Codex => {
                let thread = self
                    .targets
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .iter()
                    .find(|target| target.provider == provider && target.session_id == session)
                    .and_then(|target| target.thread_id.clone())
                    .unwrap_or_else(|| session.to_owned());
                // A thread its command line's daemon holds takes both, with
                // or without a terminal on it; one the desktop app holds
                // takes a steer only.
                let daemon = self.codex.daemon_holds(&self.paths.codex_data, &thread);
                let open = codex::thread_open(&self.paths.codex_data, &thread);
                TurnControls {
                    steer: open && self.codex_takes_steer(),
                    stop: daemon,
                }
            }
            Provider::Antigravity => {
                let takes = self.antigravity_takes_steer(session);
                TurnControls {
                    steer: takes,
                    stop: takes,
                }
            }
            Provider::DeepSeek => TurnControls {
                steer: self.deepseek_takes_steer(session),
                stop: self
                    .deepseek
                    .as_ref()
                    .is_some_and(|channel| channel.takes_stop(session)),
            },
            provider if self.to_server(provider, session) => TurnControls {
                steer: false,
                stop: self.acp_running(provider, session),
            },
            _ => TurnControls::default(),
        }
    }
}
