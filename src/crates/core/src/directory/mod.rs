//! The session directory: the one place that says where every session
//! stands. It joins what its agent says of it (`agents::sessions`: its own
//! list where it keeps one, else its log) with what Agent HUD put away
//! itself (`archive`), and gives each session its state, the session it
//! comes from, who has it open and what may be done with it. The lists, the
//! pages and the actions read it here; none of them works it out again.
//!
//! The rules are the same for every agent:
//! - sessions remain visible when their agent omits them from its list;
//! - a child is listed where its parent is, whatever its own age;
//! - an archived session is in the Archived view alone, a deleted one
//!   nowhere.
use crate::{archive::Archive, compressed, demo::is_demo, starters, AgentHudCore, LogHead};
use agent_hud_agents::sessions::{Above, Link, OwnLists, There};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::OnceLock,
};

mod can;
mod excerpt;
mod page;

#[cfg(test)]
use can::can;
pub(crate) use can::opened;
#[cfg(test)]
pub(crate) use can::Opened;

/// Where a session stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum State {
    /// Its agent lists it, and it is not put away here.
    Listed,
    /// Archived by its agent, and when, where it says: only that agent
    /// restores it.
    Archived(Option<i64>),
    /// Archived here alone, as its agent cannot, would not or has not yet.
    PutAway,
    /// Its agent has it no more.
    Deleted,
    /// Its agent's list leaves it out, while its log is still there.
    Unlisted,
}

impl State {
    pub fn archived(self) -> bool {
        matches!(self, Self::Archived(_) | Self::PutAway)
    }

    fn visible(self) -> bool {
        matches!(self, Self::Listed | Self::Unlisted)
    }

    /// As the pages read it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Listed => "listed",
            Self::Archived(_) | Self::PutAway => "archived",
            Self::Deleted => "deleted",
            Self::Unlisted => "unlisted",
        }
    }
}

/// What the agent of `head`'s session says of it: its own list first, then
/// its log, which, once gone, says the session is gone too. Of one neither
/// archived nor deleted the log's start has the last word.
pub(crate) fn told(own: &OwnLists, head: &LogHead) -> There {
    // The demo's sessions are archived or not as the sample has them.
    if is_demo(&head.path) {
        return head.there();
    }
    if let Some(there) = own.named(&head.source, &head.id) {
        return there;
    }
    if head.gone {
        return There::Deleted;
    }
    let there = own
        .unnamed(&head.source, head.client.as_deref())
        .unwrap_or_else(|| head.there());
    match own.said(&head.source, &head.id) {
        Some(said) if matches!(there, There::Listed | There::Unlisted) => said.there,
        _ => there,
    }
}

impl AgentHudCore {
    /// Looks at the start of the logs that may say there what nothing else
    /// does (`Sessions::look`), each once.
    pub(crate) fn look_at_starts(&mut self) {
        let own = &self.own_lists;
        let due = self.logs.values().filter(|head| {
            head.live.parent_id.is_none()
                && !head.live.is_internal
                && !head.gone
                && own.looks_at(&head.source, &head.id, head.length, told(own, head))
        });
        let due = due
            .map(|head| {
                let log = head.origin_path.as_ref().unwrap_or(&head.path);
                (
                    log.clone(),
                    head.source.clone(),
                    head.id.clone(),
                    head.length,
                )
            })
            .collect::<Vec<_>>();
        for (log, source, id, length) in due {
            // One that can't be read now is asked again on the next pass.
            if let Ok(mut text) = compressed::text(&log) {
                self.own_lists.look(&source, &id, length, &mut text);
            }
        }
    }
}

/// Where each session stands, as of the usage projection that holds it: kept
/// for the sessions that are not simply listed.
pub(crate) struct Directory {
    states: HashMap<PathBuf, State>,
    /// Positions in this projection's selected paths, built only when asked
    /// for excerpts. A batch need not scan every other project for each id.
    by_id: OnceLock<HashMap<String, Vec<usize>>>,
}

impl Directory {
    /// Of `logs`, the one each session counts by (`AgentHudCore::select`).
    pub fn new(logs: &[&LogHead], own: &OwnLists, archive: &Archive) -> Self {
        let here = archive.marks(logs);
        let states = logs.iter().filter_map(|head| {
            let state = match (told(own, head), here.answered(head)) {
                (There::Deleted, _) => State::Deleted,
                (There::Archived(None), Some((true, at))) => State::Archived(Some(at)),
                (There::Archived(at), Some((true, _)) | None) => State::Archived(at),
                (_, Some((true, at))) => State::Archived(Some(at)),
                (There::Archived(_), Some((false, _))) => return None,
                _ if here.here(head) => State::PutAway,
                (There::Unlisted, _) => State::Unlisted,
                (There::Listed, _) => return None,
            };
            Some((head.path.clone(), state))
        });
        Self {
            states: states.collect(),
            by_id: OnceLock::new(),
        }
    }

    pub fn state(&self, log: &Path) -> State {
        self.states.get(log).copied().unwrap_or(State::Listed)
    }

    /// Whether the lists of the last days show `head`'s session: its agent
    /// lists it or leaves it out, and its log is there.
    pub fn lists(&self, head: &LogHead) -> bool {
        !head.gone && self.state(&head.path).visible()
    }
}

/// The session `id` of `source` comes from, where it is one of its own: the
/// one that started it, or that it is a side chat of, as its agent's own
/// list says, else as it was started through Agent HUD (`starters`), which
/// may be another agent's.
pub(crate) fn came_from(own: &OwnLists, source: &str, id: &str) -> Option<Above> {
    own.above(source, id).cloned().or_else(|| {
        let (source, id) = starters::of(source, id)?;
        Some(Above {
            source,
            id,
            link: Link::Started,
        })
    })
}

#[cfg(test)]
mod tests;
