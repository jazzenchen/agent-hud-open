//! Hermes.
pub mod account;
pub mod brand;
mod hooks;
mod settings;
pub mod transcript;

use crate::sessions::{said, Answer, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Source};

static SOURCES: [Source; 1] = [Source {
    reads_as: "hermes",
    location: Location::home(&["HERMES_HOME"], &[".hermes"], ""),
}];
static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&["HERMES_HOME"], &[".hermes"], "state.db"),
        Location::home(&["HERMES_HOME"], &[".hermes"], "profiles"),
    ],
    settings: &[
        Location::home(&["HERMES_HOME"], &[".hermes"], "config.yaml"),
        Location::home(&["HERMES_HOME"], &[".hermes"], "config.json"),
    ],
    sessions: &[
        Location::home(&["HERMES_HOME"], &[".hermes"], "state.db"),
        Location::home(&["HERMES_HOME"], &[".hermes"], "profiles"),
    ],
    commands: &["hermes"],
    ..Discovery::NONE
};

static SESSIONS: Sessions = Sessions {
    archived: Answer::List("its row in `state.db`: `archived`, with no time"),
    deleted: said::DELETED_WITH_ITS_ROW,
    parent: said::NO_CHILDREN_FOUND,
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: said::ASKS_FOR_A_KEY,
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "hermes",
    name: "Hermes",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};
