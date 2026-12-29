//! GitHub Copilot.
pub mod account;
pub mod brand;
mod hooks;
pub mod plans;
pub mod process;
pub mod store;
mod tokens;
pub mod transcript;

use crate::sessions::{said, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Source};

static SOURCES: [Source; 4] = [
    Source {
        reads_as: "copilot",
        location: Location::home(&["COPILOT_HOME"], &[".copilot"], "session-state"),
    },
    Source {
        reads_as: "copilot",
        location: Location::home(&["COPILOT_HOME"], &[".copilot"], "otel"),
    },
    Source {
        reads_as: "copilot",
        location: Location::named_by(&["COPILOT_OTEL_FILE_EXPORTER_PATH"], ""),
    },
    Source {
        reads_as: "copilot",
        location: Location::home(&["COPILOT_HOME"], &[".copilot"], "session-store.db"),
    },
];
static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&["COPILOT_HOME"], &[".copilot"], "session-state"),
        Location::home(&["COPILOT_HOME"], &[".copilot"], "config.json"),
    ],
    settings: &[Location::home(
        &["COPILOT_HOME"],
        &[".copilot"],
        "config.json",
    )],
    sessions: &[
        Location::home(&["COPILOT_HOME"], &[".copilot"], "session-state"),
        Location::home(&["COPILOT_HOME"], &[".copilot"], "otel"),
    ],
    usage_files: &[
        Location::named_by(&["COPILOT_OTEL_FILE_EXPORTER_PATH"], ""),
        Location::home(&["COPILOT_HOME"], &[".copilot"], "session-store.db"),
    ],
    commands: &["copilot"],
    cli_task: Some(process::task),
    ..Discovery::NONE
};

static SESSIONS: Sessions = Sessions {
    archived: said::ARCHIVES_NONE,
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: said::NO_CHILDREN_FOUND,
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: said::KEEPS_NO_ARCHIVE,
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "copilot",
    name: "GitHub Copilot",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: Some(&transcript::TURNS),
    items: None,
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};
