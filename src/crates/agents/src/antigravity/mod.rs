//! Antigravity.
pub mod account;
pub mod acp;
pub mod brand;
mod buckets;
mod cli;
mod hooks;
mod merge;
pub mod permissions;
pub mod plans;
pub mod process;
pub mod proto;
mod quota_ways;
mod quotas;
mod reducer;
pub mod routes;
pub mod statusline;
pub mod transcript;
mod usage;
pub mod viewed;

use crate::sessions::{said, Action, Answer, Cannot, Holder, Sessions};
use crate::Discovery;
use crate::{Agent, Carries, Channel, PerOs, Support};
use crate::{Location, Source};

/// Antigravity's running language server, found and called on loopback: its
/// quota, and the permission requests it waits on. Platform runs it in
/// `platform/src/clients/antigravity/`.
pub static LOCAL_SERVICE: Channel = Channel {
    name: "Antigravity's local language server",
    carries: &[Carries::Requests, Carries::Quota],
    support: PerOs {
        macos: Support::Verified(()),
        windows: Support::Unverified(()),
        linux: Support::Unverified(()),
    },
};

/// Account reads are independently qualified from the permission observer and
/// remote control operations. Windows currently supports read-only discovery.
pub static ACCOUNT_SERVICE: Channel = Channel {
    name: "Antigravity's local account service",
    carries: &[Carries::Quota],
    support: PerOs {
        macos: Support::Verified(()),
        windows: Support::Unverified(()),
        linux: Support::Unverified(()),
    },
};

static SOURCES: [Source; 7] = [
    Source {
        reads_as: "antigravity",
        location: Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity-cli"),
    },
    Source {
        reads_as: "antigravity",
        location: Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity-cli/conversations",
        ),
    },
    // The folder Agent HUD gives the command line's ACP server
    // (`acp::OWN_FOLDER`), which holds the sessions it starts there.
    Source {
        reads_as: "antigravity",
        location: Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity-agent-hud"),
    },
    Source {
        reads_as: "antigravity",
        location: Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity-agent-hud/conversations",
        ),
    },
    Source {
        reads_as: "antigravity",
        location: Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity"),
    },
    Source {
        reads_as: "antigravity",
        location: Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity/conversations",
        ),
    },
    Source {
        reads_as: "antigravity",
        location: Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity-ide"),
    },
];
static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity"),
        Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity-cli"),
        Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity-ide"),
    ],
    settings: &[Location::home(
        &["GEMINI_CLI_HOME"],
        &[".gemini"],
        "config/hooks.json",
    )],
    sessions: &[
        Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity/conversations",
        ),
        Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity/brain"),
        Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity-cli/conversations",
        ),
        Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity-cli/brain"),
        Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity-agent-hud/conversations",
        ),
        Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity-agent-hud/brain",
        ),
        Location::home(
            &["GEMINI_CLI_HOME"],
            &[".gemini"],
            "antigravity-ide/conversations",
        ),
        Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], "antigravity-ide/brain"),
    ],
    commands: &["agy", "antigravity"],
    apps: &["Antigravity", "Antigravity IDE"],
    session_target: Some(conversation_target),
    ..Discovery::NONE
};

/// An Antigravity session opens on its conversation in the app, with its
/// folder; its CLI has no conversation to open.
fn conversation_target(
    id: &str,
    cwd: Option<&str>,
    client: Option<&str>,
) -> Option<serde_json::Value> {
    let id = id.strip_prefix("antigravity:")?;
    (client != Some("CLI"))
        .then(|| serde_json::json!({"kind":"antigravity-conversation","id":id,"cwd":cwd}))
}

static SESSIONS: Sessions = Sessions {
    archived: Answer::Log("the conversation's annotation: `archived`"),
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: Answer::Log("`parent_id` of its trajectory"),
    unnamed: None,
    look: None,
    holder: Holder::Lock("the app's presence lock on the conversation"),
    archive: Action::Client {
        client: "antigravity",
        through: "its app's language server, while it runs: `ConversationService/UpdateConversation`, `annotations.archived`",
        others: Cannot::NotYet,
    },
    take: Action::No(
        Cannot::NotYet,
        "its agy reads none of the app's lock, so one taken could be written by both",
    ),
};

pub static AGENT: Agent = Agent {
    id: "antigravity",
    name: "Antigravity",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: Some(&LOCAL_SERVICE),
    program: Some(process::PROGRAM),
    replies: None,
    acp: Some(&acp::ACP),
    turns: Some(&transcript::TURNS),
    items: Some(&transcript::ITEMS),
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Os;

    /// Agent HUD reads the sessions it starts over ACP where the server is
    /// told to keep them.
    #[test]
    fn the_acp_servers_own_folder_is_read() {
        let read = |path: &str| SOURCES.iter().any(|source| source.location.path == path);
        assert!(read(acp::OWN_FOLDER));
        assert!(read(&format!("{}/conversations", acp::OWN_FOLDER)));
        let sessions = DISCOVERY.sessions.iter().map(|location| location.path);
        assert!(sessions
            .into_iter()
            .any(|path| path == format!("{}/brain", acp::OWN_FOLDER)));
    }

    #[test]
    fn local_service_runs_on_all_supported_desktop_oses() {
        for os in [Os::MacOs, Os::Windows, Os::Linux] {
            assert!(LOCAL_SERVICE.runs_on(os), "{os:?}");
            assert_ne!(LOCAL_SERVICE.support.on(os).label(), "unsupported");
        }
    }
}
