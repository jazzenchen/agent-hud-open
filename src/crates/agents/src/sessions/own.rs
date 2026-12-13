//! The lists agents keep of their own sessions, beside the sessions' logs,
//! as last read. Where one says something of a session, it is the agent's
//! word on it, over what the log says.
use super::{Start, There};
use crate::{claude::transcript::ClaudeDesktopIndex, deepseek::archived::ArchivedSessions};
use std::{collections::HashMap, io::BufRead, path::PathBuf};

/// What a session is to the one it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Link {
    /// An agent at work for it, with a log of its own.
    SubAgent,
    /// A session of its own that it started.
    Started,
    /// Its owner's aside to it.
    SideChat,
}

/// The session another one comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Above {
    /// Its agent, which may be another than the session's own.
    pub source: String,
    pub id: String,
    pub link: Link,
}

/// What an agent's own list says of one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub there: There,
    pub above: Option<Above>,
}

/// An agent's own list, by the ids sessions have here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnList {
    pub named: HashMap<String, Named>,
}

/// Every list read, each kept by its agent's own reader.
#[derive(Clone, Default)]
pub struct OwnLists {
    /// The Claude desktop app's tabs.
    pub claude: ClaudeDesktopIndex,
    pub(super) deepseek: ArchivedSessions,
    /// What the logs looked at say at their start (`Sessions::look`), by
    /// agent and id, with how long each log was then. The start of a log
    /// does not change: one that said something, or nothing, is not looked
    /// at again.
    starts: HashMap<String, HashMap<String, (u64, Start)>>,
}

impl OwnLists {
    /// Reads again what changed; true when that says something new.
    pub fn refresh(&mut self, roots: &[(PathBuf, &'static str)]) -> bool {
        let claude = self.claude.refresh(roots);
        self.deepseek.refresh(roots) || claude
    }

    /// `source`'s own list, where it keeps one and it was found.
    pub fn of(&self, source: &str) -> Option<&OwnList> {
        let list = match source {
            "claude" => &self.claude.list,
            "deepseek" => &self.deepseek.list,
            _ => return None,
        };
        (!list.named.is_empty()).then_some(list)
    }

    /// What `source`'s own list says of the session `id`; None where it
    /// does not name it, or the agent keeps no list.
    pub fn named(&self, source: &str, id: &str) -> Option<There> {
        Some(self.of(source)?.named.get(id)?.there)
    }

    /// What a session is that `source`'s own list leaves out and whose log
    /// names `client` (`Sessions::unnamed`); None where its log says.
    pub fn unnamed(&self, source: &str, client: Option<&str>) -> Option<There> {
        self.of(source)?;
        let unnamed = crate::by_id(source)?.sessions?.unnamed?;
        Some(unnamed(client))
    }

    /// Whether the start of a log of `source`'s is still to be looked at:
    /// its session is one its agent's own list does not name, for an agent
    /// that keeps none any, `there` is where it stands by the rest, and
    /// `length` how long the log is.
    pub fn looks_at(&self, source: &str, id: &str, length: u64, there: There) -> bool {
        let Some(sessions) = crate::by_id(source).and_then(|agent| agent.sessions) else {
            return false;
        };
        let asked = match sessions.unnamed {
            Some(_) => There::Unlisted,
            None => There::Listed,
        };
        let known = || self.starts.get(source)?.get(id);
        sessions.look.is_some()
            && there == asked
            && known().is_none_or(|(then, said)| *said == Start::Short && *then != length)
    }

    /// Looks at the start of such a log, and keeps what it says.
    pub fn look(&mut self, source: &str, id: &str, length: u64, log: &mut dyn BufRead) {
        let sessions = crate::by_id(source).and_then(|agent| agent.sessions);
        if let Some(look) = sessions.and_then(|sessions| sessions.look) {
            let starts = self.starts.entry(source.to_owned()).or_default();
            starts.insert(id.to_owned(), (length, look(log)));
        }
    }

    /// What the start of a session's log said of it.
    pub fn said(&self, source: &str, id: &str) -> Option<&Named> {
        match &self.starts.get(source)?.get(id)?.1 {
            Start::Says(named) => Some(named),
            _ => None,
        }
    }

    /// The session `id` comes from, by `source`'s own list or the start of
    /// its log.
    pub fn above(&self, source: &str, id: &str) -> Option<&Above> {
        let listed = self.of(source).and_then(|list| list.named.get(id));
        listed.or_else(|| self.said(source, id))?.above.as_ref()
    }
}
