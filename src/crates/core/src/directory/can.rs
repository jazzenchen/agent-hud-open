//! Who has a session open, and what may be done with it: the agent's own
//! data (`agents::Sessions`) over where the session stands.
use super::State;
use crate::{AgentHudCore, LogHead};
use agent_hud_agents::{
    claude::processes::ClaudeProcesses,
    naming::surfaces::{self, Surface},
    sessions::{Entry, Holder},
    split,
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

impl AgentHudCore {
    /// What may be done with the main session of `head` that stands so, from
    /// Agent HUD: `archive`, by its `agent` too or `here` alone; `restore`;
    /// `take` it over.
    pub(crate) fn may(&self, head: &LogHead, state: State) -> Value {
        can(
            &head.source,
            state,
            self.entry(head).is_some(),
            client(head),
        )
    }

    /// The entry its agent's own list has of `head`'s session.
    fn entry(&self, head: &LogHead) -> Option<&Entry> {
        self.own_lists.entry(&head.source, &head.id)
    }

    /// How its agent is asked about `head`'s session (`delivery::SessionRef`).
    pub(crate) fn asked_as(&self, head: &LogHead) -> Value {
        json!({
            "source": head.source,
            "id": head.id,
            "client": client(head),
            "listedAs": self.entry(head).map(|entry| &entry.id),
            "folder": head.cwd,
            "below": self.own_lists.below(&head.source, &head.id),
        })
    }

    /// What archiving `head`'s session does in its agent beyond that, as far
    /// as its own list says: whether a `worktree` made for it is deleted, and
    /// the `sessions` archived along with it, each by its id and title. One
    /// at work now is left as it is there, and so are those below it. Null
    /// where it does nothing more.
    pub(crate) fn archive_takes(&self, head: &LogHead, now: i64) -> Value {
        let state = self
            .usage_projection
            .as_ref()
            .map_or(State::Listed, |kept| kept.directory.state(&head.path));
        if self.may(head, state)["archive"] != "agent" {
            return Value::Null;
        }
        let worktree = self.entry(head).is_some_and(|entry| entry.worktree);
        let logs = self.selected();
        let log = |id: &str| {
            let mut own = logs.iter().copied();
            own.find(|log| log.source == head.source && log.id == id)
        };
        let presentation = self.presentation(now);
        let rests = |id: &str| {
            log(id).is_none_or(|log| {
                let state = presentation.session_state(log, None);
                !matches!(state, "running" | "waiting")
            })
        };
        let along = self.own_lists.goes_along(&head.source, &head.id, rests);
        if !worktree && along.is_empty() {
            return Value::Null;
        }
        let titles = self.usage_projection.as_ref().map(|kept| &kept.titles);
        let sessions = along.into_iter().map(|id| {
            let title = titles.and_then(|titles| titles.get(id)).cloned();
            let title = title.or_else(|| Some(log(id)?.title.clone()));
            json!({"id":id,"title":title.filter(|title| !title.is_empty())})
        });
        json!({"worktree":worktree,"sessions":sessions.collect::<Vec<_>>()})
    }
}

/// The client `head`'s session is of, one of its agent's (`split`).
fn client(head: &LogHead) -> &str {
    split::of_log(&head.source, head.client.as_deref())
}

/// What may be done with a main session of `source` that stands so, which its
/// agent's own list names (`listed`) or not, and which is `client`'s.
pub(super) fn can(source: &str, state: State, listed: bool, client: &str) -> Value {
    let sessions = agent_hud_agents::by_id(source).and_then(|agent| agent.sessions);
    let archives =
        sessions.is_some_and(|sessions| sessions.archive.cannot(listed, client).is_none());
    let takes = sessions.is_some_and(|sessions| sessions.take.takes());
    let there = matches!(state, State::Listed | State::Unlisted);
    json!({
        "archive": there.then_some(if archives { "agent" } else { "here" }),
        "restore": match state {
            State::PutAway => true,
            State::Archived(_) => archives,
            _ => false,
        },
        "take": there && takes,
    })
}
