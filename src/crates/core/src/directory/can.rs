//! Who has a session open, and what may be done with it: the agent's own
//! data (`agents::Sessions`) over where the session stands.
use super::State;
use agent_hud_agents::{
    claude::processes::ClaudeProcesses,
    naming::surfaces::{self, Surface},
    sessions::{Action, Holder},
};
use serde_json::{json, Value};

/// Who has a session open, as far as the passes know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Opened {
    Nobody,
    By(Surface),
    /// Its agent keeps a lock on it, which is looked at only when a person
    /// asks (the host's `takeover`).
    Ask,
    CannotTell,
}

impl Opened {
    pub fn json(&self) -> Value {
        match self {
            Self::Nobody => json!({"state":"nobody"}),
            Self::By(surface) => json!({"state":"open","by":surface.tag()}),
            Self::Ask => json!({"state":"ask"}),
            Self::CannotTell => json!({"state":"cannotTell"}),
        }
    }
}

/// Who has the session `id` of `source` open.
pub(crate) fn opened(source: &str, id: &str, processes: &ClaudeProcesses) -> Opened {
    let sessions = agent_hud_agents::by_id(source).and_then(|agent| agent.sessions);
    match sessions.map(|sessions| sessions.holder) {
        // A registry no process has written to yet says nothing.
        Some(Holder::Registry(_)) if !processes.registers() => Opened::CannotTell,
        Some(Holder::Registry(_)) => processes.client(id).map_or(Opened::Nobody, |client| {
            Opened::By(surfaces::from_log(source, Some(client), None))
        }),
        Some(Holder::Lock(_)) => Opened::Ask,
        Some(Holder::CannotTell(_)) | None => Opened::CannotTell,
    }
}

/// What may be done with a main session of `source` that stands so:
/// `archive`, by its `agent` too or `here` alone; `restore`; `take` it over.
pub(crate) fn can(source: &str, state: State) -> Value {
    let sessions = agent_hud_agents::by_id(source).and_then(|agent| agent.sessions);
    let takes = |action: fn(&agent_hud_agents::Sessions) -> Action| {
        sessions.is_some_and(|sessions| action(sessions).takes())
    };
    let archives = takes(|sessions| sessions.archive);
    let there = matches!(state, State::Listed | State::CannotTell);
    json!({
        "archive": there.then_some(if archives { "agent" } else { "here" }),
        "restore": match state {
            State::PutAway => true,
            State::Archived(_) => archives,
            _ => false,
        },
        "take": there && takes(|sessions| sessions.take),
    })
}
