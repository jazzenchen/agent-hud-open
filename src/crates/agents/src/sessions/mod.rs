//! What an agent says of its own sessions, and what may be done with them,
//! as data (docs/agent-contract.md, "Sessions"): where its answer to each of
//! three questions comes from (is a session there, whose child is it, who has
//! it open) and which actions it takes. The engine asks there and nowhere
//! else; core's session directory joins the answers with what Agent HUD
//! itself put away.
//!
//! An answer an agent does not give is written out as such
//! (`Answer::CannotTell`), never filled in with a likely one.
mod kept;
mod own;

pub use kept::PLACES;
pub use own::{Above, Entry, Link, Named, OwnList, OwnLists};
use serde::Serialize;

/// Whether a session is there, as its agent says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum There {
    /// Its agent lists it.
    #[default]
    Listed,
    /// Its agent put it away, and when in milliseconds, where it says.
    Archived(Option<i64>),
    /// Its agent has it no more. A log left behind still counts its tokens.
    Deleted,
    /// Its agent's list leaves it out, while its log is still there: one its
    /// agent never lists, or one that may have been deleted. Nothing says
    /// it was archived.
    Unlisted,
}

impl There {
    /// `Archived`, with no time, or `Listed`.
    pub fn archived_if(archived: bool) -> Self {
        match archived {
            true => Self::Archived(None),
            false => Self::Listed,
        }
    }

    /// As a log keeps it (`keep`).
    pub fn kept(archived: bool, at: Option<i64>, deleted: bool) -> Self {
        match (archived, deleted) {
            (_, true) => Self::Deleted,
            (true, false) => Self::Archived(at),
            (false, false) => Self::Listed,
        }
    }

    /// What a log keeps of it: whether it left its agent's list, when it was
    /// archived, and whether it was deleted rather.
    pub fn keep(self) -> (bool, Option<i64>, bool) {
        match self {
            Self::Listed | Self::Unlisted => (false, None, false),
            Self::Archived(at) => (true, at, false),
            Self::Deleted => (true, None, true),
        }
    }
}

/// Where an agent's answer comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The session's own log, or the record a read of its database yields:
    /// where in it.
    Log(&'static str),
    /// A list its agent keeps of its sessions (`OwnLists`): which file.
    List(&'static str),
    /// Its agent has no such thing, so the answer is always no: why.
    Never(&'static str),
    /// Nothing found says it: what is not known.
    CannotTell(&'static str),
}

/// Where it shows who has a session open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// The agent's registry of its running processes, read with every pass.
    Registry(&'static str),
    /// A lock the program that has the session holds. Looked at for one
    /// session, when a person asks: never on a pass.
    Lock(&'static str),
    /// Nothing found says it.
    CannotTell(&'static str),
}

/// Why an agent does not archive a session for Agent HUD, as a code the
/// windows word (docs/agent-contract.md, "Acting on a session").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Cannot {
    /// This program keeps no archive of its sessions: a command line whose
    /// agent may have an app that does.
    NoArchive,
    /// Its app archives, and offers other programs no way to.
    AppOnly,
    /// It asks other programs for an API key, which the person would have to
    /// give.
    NeedsKey,
    /// Agent HUD does not do it for this agent yet: its way in was not tried
    /// on a real session.
    NotYet,
    /// The copy on this computer is from before it had a way in.
    NeedsUpdate,
    /// The command line Agent HUD would ask is not on this computer.
    NotInstalled,
    /// The agent is asked from the session's folder, which is gone.
    FolderGone,
    /// The person turned Agent HUD's way to this agent off.
    TurnedOff,
}

/// Whether an agent takes an action on one of its sessions from Agent HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// It does: through what.
    Takes(&'static str),
    /// It does, for the sessions its own list names (`Answer::List`) alone:
    /// through what. They are those of `client`, one of its clients; the
    /// others have no such thing (`Cannot::NoArchive`).
    Listed {
        client: &'static str,
        through: &'static str,
    },
    /// It does, for the sessions of `client` alone, one of its clients:
    /// through what. `others`: why not for the rest.
    Client {
        client: &'static str,
        through: &'static str,
        others: Cannot,
    },
    /// It does not, or no way in was found: why, and what is known of it.
    No(Cannot, &'static str),
}

impl Action {
    /// Whether it takes it for any session at all.
    pub fn takes(self) -> bool {
        !matches!(self, Self::No(..))
    }
    /// Why it does not take it for one session, which its agent's own list
    /// names (`listed`) or not, and which is `client`'s
    /// (`crate::split::of_log`); None where it does.
    pub fn cannot(self, listed: bool, client: &str) -> Option<Cannot> {
        match self {
            Self::Takes(_) => None,
            Self::Listed { .. } => (!listed).then_some(Cannot::NoArchive),
            Self::Client {
                client: own,
                others,
                ..
            } => (own != client).then_some(others),
            Self::No(why, _) => Some(why),
        }
    }
    /// The same for the sessions of `client`, whichever they are.
    pub fn cannot_of(self, client: &str) -> Option<Cannot> {
        match self {
            Self::Listed { client: own, .. } => self.cannot(own == client, client),
            _ => self.cannot(false, client),
        }
    }
    /// The client of `agent`'s that does it, by the name people know it by.
    pub fn done_by(self, agent: &'static crate::Agent) -> &'static str {
        match self {
            Self::Listed { client, .. } | Self::Client { client, .. } => {
                crate::split::split_off(client).map_or(agent.name, |client| client.name)
            }
            _ => agent.name,
        }
    }
}

/// Looks at the start of a log (`Sessions::look`), given its text.
pub type Look = fn(log: &mut dyn std::io::BufRead) -> Start;

/// What the start of a log says of its session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    Says(Named),
    Nothing,
    /// It is too short to say yet.
    Short,
}

/// An agent's answers about its sessions, and the actions it takes.
pub struct Sessions {
    /// Is it there: how the agent says it archived a session.
    pub archived: Answer,
    /// Is it there: how it says it deleted one. A log that is gone is a
    /// session that is gone for every agent; this is for what it says while
    /// the log, or the database that holds it, is still there.
    pub deleted: Answer,
    /// Whose child is it.
    pub parent: Answer,
    /// What a session is that the agent's own list does not name, by the
    /// client its log names. None where it keeps no such list, or one of the
    /// archived alone: its log then says.
    pub unnamed: Option<fn(client: Option<&str>) -> There>,
    /// What a log says at its start of where its session stands. Asked of
    /// the sessions its agent's list leaves out (`unnamed`), or where it
    /// keeps none that is read here, of every one listed.
    pub look: Option<Look>,
    /// Who has it open.
    pub holder: Holder,
    /// Archiving a session there, and restoring it.
    pub archive: Action,
    /// Taking a session over into Agent HUD, and letting it go.
    pub take: Action,
}

/// The reasons that are the same for many agents.
pub(crate) mod said {
    use super::{Action, Answer, Cannot, Holder};

    /// A database the sessions are rows of: one deleted leaves no row.
    pub const DELETED_WITH_ITS_ROW: Answer =
        Answer::Never("a deleted session leaves its database, and its log here goes with it");
    /// A log file or folder per session.
    pub const DELETED_WITH_ITS_FILE: Answer =
        Answer::Never("a deleted session's log is gone, and its session with it");
    pub const ARCHIVE_NOT_FOUND: Answer = Answer::CannotTell(
        "whether it archives sessions: nothing in what is read says so, and every session with a log counts as listed",
    );
    pub const ARCHIVES_NONE: Answer =
        Answer::Never("it keeps no archive of these sessions, so every one with a log is listed");
    pub const NO_CHILDREN_FOUND: Answer =
        Answer::CannotTell("its sessions' parents: none is named in what is read");
    pub const HOLDER_NOT_FOUND: Holder =
        Holder::CannotTell("nothing found says which program has a session open");
    pub const KEEPS_NO_ARCHIVE: Action =
        Action::No(Cannot::NoArchive, "it keeps no archive of these sessions");
    pub const ARCHIVED_IN_ITS_APP: Action = Action::No(
        Cannot::AppOnly,
        "its app does it, and no documented way for another program was found",
    );
    pub const ASKS_FOR_A_KEY: Action = Action::No(
        Cannot::NeedsKey,
        "its local server does it, for who has an API key of its own",
    );
    pub const NOT_TAKEN_OVER: Action =
        Action::No(Cannot::NotYet, "Agent HUD does not take its sessions over");
}

#[cfg(test)]
mod tests;
