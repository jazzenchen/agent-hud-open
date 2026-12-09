//! What a person may do to a session's turn in progress from a page or a
//! phone: put words into it (steer) and stop it, by what its client takes
//! now. Neither Claude Code nor Codex takes either from outside: Codex
//! takes messages only through its queue.
use super::*;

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
