//! Kimi.
pub mod acp;
pub mod brand;
pub mod hooks;
pub mod kap;
pub mod process;
pub mod sign_in;
pub mod transcript;

use crate::sessions::{said, Action, Answer, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Source};

static SOURCES: [Source; 2] = [
    Source {
        reads_as: "kimi",
        location: Location::home(&["KIMI_CODE_HOME"], &[".kimi-code"], "sessions"),
    },
    Source {
        reads_as: "kimi",
        location: Location::home(&[], &[".kimi"], "sessions"),
    },
];
static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&["KIMI_CODE_HOME"], &[".kimi-code"], ""),
        Location::home(&[], &[".kimi"], "sessions"),
    ],
    settings: &[
        Location::home(&["KIMI_CODE_HOME"], &[".kimi-code"], "config.toml"),
        Location::home(&["KIMI_CODE_HOME"], &[".kimi-code"], "credentials"),
        Location::home(
            &["KIMI_CODE_HOME"],
            &[".kimi-code"],
            "credentials/kimi-code.json",
        ),
    ],
    sessions: &[
        Location::home(&["KIMI_CODE_HOME"], &[".kimi-code"], "sessions"),
        Location::home(&[], &[".kimi"], "sessions"),
    ],
    commands: &["kimi"],
    credentials_env: &["KIMI_CODE_API_KEY", "KIMI_API_KEY"],
    ..Discovery::NONE
};

static SESSIONS: Sessions = Sessions {
    archived: Answer::Log("`state.json`: `archived`, `archivedAt`"),
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: Answer::Log("the session folder a sub-agent's log is in"),
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: Action::Takes("its KAP server, or one started for it: `:archive`, `:restore`"),
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "kimi",
    name: "Kimi",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: Some(process::PROGRAM),
    replies: None,
    acp: Some(&acp::ACP),
    turns: Some(&transcript::TURNS),
    items: Some(&transcript::ITEMS),
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};
