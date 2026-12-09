//! What a person may do to a session's turn in progress from a page or a
//! phone: put words into it (steer) and stop it, by what its client takes
//! now. Neither Claude Code nor Codex takes either from outside: Codex
//! takes messages only through its queue, and its turns are stopped and
//! steered in the program that has it open (`codex_holding`).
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

/// Who has a session open now, asked when the person wants to know (a mark
/// on a session's page) or when a stop or steer comes: never on every pass,
/// since naming a holder looks at the processes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holding {
    /// Nothing has it open: a message runs at once, in `codex exec resume`
    /// or the desktop app.
    Nobody,
    /// Agent HUD runs it itself (`codex exec resume`).
    AgentHud,
    /// Another program has it open, named where known: it takes messages
    /// from the queue, and its turns are stopped and steered there.
    Elsewhere(Option<String>),
}

impl LocalClients {
    /// Who has Codex session `session` open now.
    pub fn codex_holding(&self, session: &str) -> Holding {
        let data = &self.paths.codex_data;
        if !valid_uuid(session) || !codex::thread_open(data, session) {
            return Holding::Nobody;
        }
        let lock = data
            .join("thread-writer-locks")
            .join(format!("{session}.lock"));
        match crate::os::file_holder(&lock) {
            Some(name) if name == crate::os::OURS => Holding::AgentHud,
            name => Holding::Elsewhere(name),
        }
    }

    /// A stop or a steer of a Codex turn, refused naming the program that
    /// has it open: Codex's turns are stopped and steered only there.
    pub(super) fn codex_turn_refused(&self, request: &SendRequest) -> Option<Failure> {
        let turn = matches!(request.operation, Operation::Steer | Operation::Interrupt);
        (request.provider == Provider::Codex && turn)
            .then(|| Failure::Rejected(self.codex_holding(&request.session_id).turn_refused()))
    }
}

impl Holding {
    /// The code a stop or a steer of this session's turn is refused with,
    /// naming who has it open.
    pub fn turn_refused(&self) -> String {
        undelivered::turn_elsewhere(match self {
            Self::Elsewhere(name) => name.as_deref(),
            Self::AgentHud => Some(crate::os::OURS),
            Self::Nobody => None,
        })
    }
}
