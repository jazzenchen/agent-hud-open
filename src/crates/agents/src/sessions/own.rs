//! The lists agents keep of their own sessions, beside the sessions' logs,
//! as last read. Where one says something of a session, it is the agent's
//! word on it, over what the log says.
use super::There;
use crate::{claude::transcript::ClaudeDesktopIndex, deepseek::archived::ArchivedSessions};
use std::{collections::HashMap, path::PathBuf};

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

    /// The session `source`'s own list says `id` comes from.
    pub fn above(&self, source: &str, id: &str) -> Option<&Above> {
        self.of(source)?.named.get(id)?.above.as_ref()
    }
}
