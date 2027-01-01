//! CodeBuddy, CodeBuddy CN and WorkBuddy, Tencent's AI coding clients.
pub mod account;
pub mod brand;
mod hooks;
mod items;
mod limits;
pub mod transcript;

use crate::sessions::{said, Answer, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Source};

static CODEBUDDY_SOURCES: [Source; 1] = [Source {
    reads_as: "codebuddy",
    location: Location {
        not_if: Some(".workbuddy"),
        ..Location::home(&["CODEBUDDY_CONFIG_DIR"], &[".codebuddy"], "projects")
    },
}];
/// The international WorkBuddy AI build keeps the same files in
/// `~/.workbuddy-ai` (#157); its hooks are not installed, only its sessions read.
static WORKBUDDY_SOURCES: [Source; 2] = [
    Source {
        reads_as: "workbuddy",
        location: Location::home(&[], &[".workbuddy"], "projects"),
    },
    Source {
        reads_as: "workbuddy",
        location: Location::home(&[], &[".workbuddy-ai"], "projects"),
    },
];
static CODEBUDDY_DISCOVERY: Discovery = Discovery {
    storage: &[
        Location {
            not_if: Some(".workbuddy"),
            ..Location::home(&["CODEBUDDY_CONFIG_DIR"], &[".codebuddy"], "projects")
        },
        Location::app_data(&["CodeBuddy"], "User/globalStorage/state.vscdb"),
    ],
    settings: &[Location {
        not_if: Some(".workbuddy"),
        ..Location::home(&["CODEBUDDY_CONFIG_DIR"], &[".codebuddy"], "settings.json")
    }],
    sessions: &[Location {
        not_if: Some(".workbuddy"),
        ..Location::home(&["CODEBUDDY_CONFIG_DIR"], &[".codebuddy"], "projects")
    }],
    commands: &["codebuddy"],
    apps: &["CodeBuddy"],
    ..Discovery::NONE
};
static CODEBUDDY_CN_DISCOVERY: Discovery = Discovery {
    storage: &[Location::app_data(
        &["CodeBuddy CN"],
        "User/globalStorage/state.vscdb",
    )],
    settings: &[Location::app_data(&["CodeBuddy CN"], "User/settings.json")],
    commands: &["codebuddy-cn"],
    apps: &["CodeBuddy CN"],
    ..Discovery::NONE
};
static WORKBUDDY_DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&[], &[".workbuddy"], "projects"),
        Location::home(&[], &[".workbuddy"], "workbuddy.db"),
        Location::home(&[], &[".workbuddy-ai"], "projects"),
        Location::home(&[], &[".workbuddy-ai"], "workbuddy.db"),
        Location::app_data(
            &["CodeBuddyExtension"],
            "Data/Public/auth/workbuddy-desktop.info",
        ),
    ],
    settings: &[
        Location::home(&[], &[".workbuddy"], "settings.json"),
        Location::home(&[], &[".workbuddy"], "models.json"),
    ],
    sessions: &[
        Location::home(&[], &[".workbuddy"], "projects"),
        Location::home(&[], &[".workbuddy"], "workbuddy.db"),
        Location::home(&[], &[".workbuddy-ai"], "projects"),
        Location::home(&[], &[".workbuddy-ai"], "workbuddy.db"),
    ],
    // The Linux desktop launcher opens WorkBuddy even for `workbuddy --version`.
    apps: &["WorkBuddy"],
    ..Discovery::NONE
};
/// The international desktop build's own folder, as above. Only its presence
/// is used to detect the international client; its sessions stay read as
/// `workbuddy`, and the international provider reads no local auth from it.
static WORKBUDDY_INTL_DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&[], &[".workbuddy-ai"], "projects"),
        Location::home(&[], &[".workbuddy-ai"], "workbuddy.db"),
    ],
    ..Discovery::NONE
};

const SESSIONS: Sessions = Sessions {
    archived: said::ARCHIVES_NONE,
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: Answer::Log("the session folder a sub-agent's log is in"),
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: said::KEEPS_NO_ARCHIVE,
    take: said::NOT_TAKEN_OVER,
};
static CODEBUDDY_SESSIONS: Sessions = SESSIONS;
static WORKBUDDY_SESSIONS: Sessions = Sessions {
    archived: Answer::List("its row in `workbuddy.db`: `status` is `archived`, with no time"),
    deleted: Answer::List("its row in `workbuddy.db`: `deleted_at`"),
    archive: said::ARCHIVED_IN_ITS_APP,
    ..SESSIONS
};

pub static CODEBUDDY: Agent = Agent {
    id: "codebuddy",
    name: "CodeBuddy",
    sessions: Some(&CODEBUDDY_SESSIONS),
    hooks: Some(&hooks::CODEBUDDY),
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: Some(&items::ITEMS),
    sources: crate::everywhere(&CODEBUDDY_SOURCES),
    discovery: &CODEBUDDY_DISCOVERY,
};

pub static CODEBUDDY_CN: Agent = Agent {
    id: "codebuddy-cn",
    name: "CodeBuddy CN",
    sessions: None,
    hooks: None,
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: crate::everywhere(&[]),
    discovery: &CODEBUDDY_CN_DISCOVERY,
};

pub static WORKBUDDY: Agent = Agent {
    id: "workbuddy",
    name: "WorkBuddy",
    sessions: Some(&WORKBUDDY_SESSIONS),
    hooks: Some(&hooks::WORKBUDDY),
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: Some(&items::ITEMS),
    sources: crate::everywhere(&WORKBUDDY_SOURCES),
    discovery: &WORKBUDDY_DISCOVERY,
};

pub static WORKBUDDY_INTL: Agent = Agent {
    id: "workbuddy-intl",
    name: "WorkBuddy International",
    sessions: None,
    hooks: None,
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: crate::everywhere(&[]),
    discovery: &WORKBUDDY_INTL_DISCOVERY,
};
