//! ZCode: its desktop app and its CLI keep their sessions, their calls and
//! their conversations in one database (`~/.zcode/cli/db/db.sqlite`), read
//! by `transcript` and `conversation`, and its plan balance in
//! `~/.zcode/v2/credentials.json` (`account`).
pub mod account;
pub mod brand;
pub mod conversation;
#[cfg(test)]
mod fixtures;
mod hooks;
pub mod transcript;

use crate::sessions::{said, Answer, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Source};

static SOURCES: [Source; 1] = [Source {
    reads_as: "zcode",
    location: Location::home(&[], &[".zcode"], "cli/db"),
}];
static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&[], &[".zcode"], "cli/db/db.sqlite"),
        Location::home(&[], &[".zcode"], "v2/credentials.json"),
    ],
    settings: &[Location::home(&[], &[".zcode"], "cli/config.json")],
    sessions: &[Location::home(&[], &[".zcode"], "cli/db/db.sqlite")],
    commands: &["zcode"],
    apps: &["ZCode"],
    ..Discovery::NONE
};

/// Its database and its desktop app's task list each tell of both, apart.
static SESSIONS: Sessions = Sessions {
    archived: Answer::Log("its row: `time_archived`; its task: `archived`"),
    deleted: Answer::Log("its row: `time_deleted`; its task: `deleted`, `cli_deleted`"),
    parent: Answer::Log("its row: `parent_id`, or its task's link"),
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: said::ARCHIVED_IN_ITS_APP,
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "zcode",
    name: "ZCode",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: Some(&conversation::TURNS),
    items: Some(&conversation::ITEMS),
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};
