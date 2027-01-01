//! Codex.
pub mod account;
pub mod brand;
mod hook_review;
mod hooks;
pub use hooks::SETUP;
pub mod archived;
mod limits;
mod live;
pub(crate) use live::question_words;
mod pi_usage;
pub mod plans;
pub mod process;
pub mod providers;
mod quota_ways;
pub mod read_receipts;
mod session_limits;
mod sources;
pub mod transcript;
mod usage;

use crate::sessions::{said, Action, Answer, Holder, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Source};

static SOURCES: [Source; 3] = [
    Source {
        reads_as: "codex-index",
        location: Location::home(&["CODEX_HOME"], &[".codex"], "session_index.jsonl"),
    },
    Source {
        reads_as: "codex",
        location: Location::home(&["CODEX_HOME"], &[".codex"], "sessions"),
    },
    Source {
        reads_as: "codex",
        location: Location::home(&["CODEX_HOME"], &[".codex"], "archived_sessions"),
    },
];
static DISCOVERY: Discovery = Discovery {
    storage: &[Location::home(&["CODEX_HOME"], &[".codex"], "")],
    settings: &[
        Location::home(&["CODEX_HOME"], &[".codex"], "config.toml"),
        Location::home(&["CODEX_HOME"], &[".codex"], "auth.json"),
        Location::home(&["CODEX_HOME"], &[".codex"], "hooks.json"),
    ],
    commands: &["codex"],
    apps: &["Codex", "ChatGPT"],
    bundles: &["com.openai.codex"],
    ..Discovery::NONE
};

static SESSIONS: Sessions = Sessions {
    archived: Answer::Log("a rollout in `archived_sessions`; when is in `state_5.sqlite` alone, which is not read here"),
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: Answer::Log("`parent_thread_id` of its first line"),
    unnamed: None,
    look: Some(sources::look),
    holder: Holder::Lock("`thread-writer-locks/<id>.lock`"),
    archive: Action::Takes("its app-server: `thread/archive`, `thread/unarchive`"),
    take: Action::Takes("Agent HUD's own Codex runs its turns"),
};

pub static AGENT: Agent = Agent {
    id: "codex",
    name: "Codex",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: Some(process::PROGRAM),
    replies: None,
    acp: None,
    turns: Some(&transcript::TURNS),
    items: Some(&transcript::ITEMS),
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};
