//! Alma (`alma.now`): a local-first desktop AI app for macOS and Windows,
//! whose conversations and the tokens each model call spent live in one
//! SQLite database, `chat_threads.db`, in its application data folder. It is
//! a chat app rather than a coding agent, but a conversation is a session and
//! a call is its usage, as Hermes's threads are.
pub mod brand;
pub mod transcript;

use crate::sessions::{said, Answer, Sessions};
use crate::{Agent, Discovery, Location, PerOs, Source, Support};

static SOURCES: [Source; 1] = [Source {
    reads_as: "alma",
    location: Location::app_data(&["Alma"], "chat_threads.db"),
}];

static DISCOVERY: Discovery = Discovery {
    storage: &[Location::app_data(&["Alma"], "chat_threads.db")],
    sessions: &[Location::app_data(&["Alma"], "chat_threads.db")],
    apps: &["Alma"],
    ..Discovery::NONE
};

static SESSIONS: Sessions = Sessions {
    archived: Answer::Log("its conversation's row in `thread_trash`, Alma's trash"),
    deleted: Answer::CannotTell(
        "what Alma keeps of a conversation emptied from its trash: not tried",
    ),
    parent: Answer::Log("its row in `chat_threads`: `parent_thread_id`"),
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: said::ARCHIVED_IN_ITS_APP,
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "alma",
    name: "Alma",
    sessions: Some(&SESSIONS),
    hooks: None,
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    // Read from Alma's own database. Checked against Alma 0.4.1955 on
    // Windows; macOS keeps the same store in the same folder and is not yet
    // checked. Alma ships for macOS and Windows only.
    sources: PerOs {
        macos: Support::Unverified(&SOURCES),
        windows: Support::Unverified(&SOURCES),
        linux: Support::Unsupported("Alma ships for macOS and Windows"),
    },
    discovery: &DISCOVERY,
};
