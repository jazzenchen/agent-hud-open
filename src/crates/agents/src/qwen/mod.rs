//! Qwen Code.
pub mod brand;
mod hooks;
pub mod running;
pub mod transcript;

use crate::sessions::{said, Action, Answer, Holder, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Source};

static SOURCES: [Source; 1] = [Source {
    reads_as: "qwen",
    location: running::PROJECTS,
}];
static DISCOVERY: Discovery = Discovery {
    storage: &[Location::home(&["QWEN_HOME"], &[".qwen"], "projects")],
    settings: &[
        Location::home(&["QWEN_HOME"], &[".qwen"], "settings.json"),
        Location::home(&["QWEN_HOME"], &[".qwen"], "oauth_creds.json"),
    ],
    sessions: &[Location::home(&["QWEN_HOME"], &[".qwen"], "projects")],
    commands: &["qwen"],
    cli_task: Some(|argv| {
        crate::brand::cli::flag(argv, &["-p", "--prompt"], |s| {
            matches!(
                s,
                "--model" | "-m" | "--output-format" | "--input-format" | "--approval-mode"
            )
        })
    }),
    ..Discovery::NONE
};

static SESSIONS: Sessions = Sessions {
    archived: Answer::Log("its log's folder, `archive`"),
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: said::NO_CHILDREN_FOUND,
    unnamed: None,
    look: None,
    holder: Holder::CannotTell(
        "its own files say which process has a session open (`running`), and only archiving looks there",
    ),
    archive: Action::Takes("its daemon, started for it: `POST /sessions/archive`, `/unarchive`"),
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "qwen",
    name: "Qwen Code",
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
