//! Factory Droid: Factory's coding agent, its CLI (`droid`) and the Factory
//! App, which keep their sessions in `~/.factory/sessions`.
//!
//! Its sessions, hooks and limits are known from Droid 1.3.0's own code and
//! docs.factory.com, not yet from a machine that runs it: every OS's entry
//! is unverified.
pub mod account;
pub mod brand;
mod hooks;
mod rules;
pub mod transcript;

use crate::sessions::{said, Answer, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, PerOs, Source, Support};

static SOURCES: [Source; 1] = [Source {
    reads_as: "droid",
    location: Location::home(&[], &[".factory"], "sessions"),
}];
static DISCOVERY: Discovery = Discovery {
    storage: &[Location::home(&[], &[".factory"], "sessions")],
    settings: &[
        Location::home(&[], &[".factory"], "settings.json"),
        Location::home(&[], &[".factory"], "hooks.json"),
    ],
    sessions: &[Location::home(&[], &[".factory"], "sessions")],
    commands: &["droid"],
    cli_task: Some(|argv| (hooks::task(argv)).then(|| crate::brand::cli::Task::new(argv.get(2)))),
    apps: &["Factory"],
    credentials_env: &["FACTORY_API_KEY"],
    ..Discovery::NONE
};

static SESSIONS: Sessions = Sessions {
    archived: Answer::Log("`<id>.settings.json`: `archivedAt`"),
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: Answer::Log("`callingSessionId` of its first line"),
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: said::ASKS_FOR_A_KEY,
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "droid",
    name: "Factory Droid",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: PerOs {
        macos: Support::Unverified(&SOURCES),
        windows: Support::Unverified(&SOURCES),
        linux: Support::Unverified(&SOURCES),
    },
    discovery: &DISCOVERY,
};
