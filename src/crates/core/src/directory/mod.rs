//! The session directory: the one place that says where every session
//! stands. It joins what its agent says of it (`agents::sessions`: its own
//! list where it keeps one, else its log) with what Agent HUD put away
//! itself (`archive`), and gives each session its state, the session it
//! comes from, who has it open and what may be done with it. The lists, the
//! pages and the actions read it here; none of them works it out again.
//!
//! The rules are the same for every agent:
//! - what is listed is what its agent lists, less what is put away here;
//! - a child is listed where its parent is, whatever its own age;
//! - an archived session is in the Archived view alone, a deleted one
//!   nowhere;
//! - one its agent's list leaves out is found by a search and not listed on
//!   the page, which shows every age. The lists of the last days show it.
use crate::{archive::Archive, compressed, demo::is_demo, starters, AgentHudCore, LogHead};
use agent_hud_agents::sessions::{Above, Link, OwnLists, There};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

mod can;
mod page;

#[cfg(test)]
pub(crate) use can::Opened;
pub(crate) use can::{can, opened};

/// Where a session stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum State {
    /// Its agent lists it, and it is not put away here.
    Listed,
    /// Put away by its agent, and when, where it says: only that agent
    /// brings it back.
    Archived(Option<i64>),
    /// Put away here alone, whatever its agent says.
    PutAway,
    /// Its agent has it no more.
    Deleted,
    /// Its agent's list leaves it out, while its log is still there.
    Unlisted,
}

impl State {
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
}

impl Directory {
    /// Of `logs`, the one each session counts by (`AgentHudCore::select`).
    pub fn new(logs: &[&LogHead], own: &OwnLists, archive: &Archive) -> Self {
        let here = archive.marks(logs);
        let states = logs.iter().filter_map(|head| {
            let state = match told(own, head) {
                _ if here.away(head) => State::PutAway,
                There::Listed => return None,
                There::Archived(_) if here.back(head) => return None,
                There::Archived(at) => State::Archived(at),
                There::Deleted => State::Deleted,
                There::Unlisted => State::Unlisted,
            };
            Some((head.path.clone(), state))
        });
        Self {
            states: states.collect(),
        }
    }

    pub fn state(&self, log: &Path) -> State {
        self.states.get(log).copied().unwrap_or(State::Listed)
    }

    /// Whether the lists of the last days show `head`'s session: its agent
    /// lists it or leaves it out, and its log is there.
    pub fn lists(&self, head: &LogHead) -> bool {
        !head.gone && matches!(self.state(&head.path), State::Listed | State::Unlisted)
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
