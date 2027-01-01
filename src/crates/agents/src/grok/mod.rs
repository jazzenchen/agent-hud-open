//! Grok CLI and Build appear together in Settings. Grok Bot is independent.
pub mod account;
pub mod acp;
pub mod bot;
pub mod brand;
pub mod build;
pub mod cache;
pub mod credits;
pub mod history;
pub mod hooks;
pub mod plans;
mod sign_in;
pub mod transcript;
mod usage;
mod weekly;

use crate::sessions::{said, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, PerOs, Source, Support};

/// Grok Bot's sessions, from its desktop cache where its place is known.
static BOT_SOURCES: [Source; 1] = [Source {
    reads_as: "grok-bot",
    location: account::CACHE_LOCATION,
}];
static CLI_SOURCES: [Source; 2] = [
    Source {
        reads_as: "grok-cli",
        location: Location::home(&["GROK_HOME"], &[".grok"], "sessions"),
    },
    Source {
        reads_as: "grok-cli",
        location: Location::home(&["GROK_HOME"], &[".grok"], "logs"),
    },
];
static CLI_DISCOVERY: Discovery = Discovery {
    // Build also creates ~/.grok. Only the CLI owns these paths.
    storage: &[Location::home(&["GROK_HOME"], &[".grok"], "bin/grok")],
    settings: &[
        Location::home(&["GROK_HOME"], &[".grok"], "hooks/agent-hud.json"),
        Location::home(&["GROK_HOME"], &[".grok"], "config.toml"),
        Location::home(&["GROK_HOME"], &[".grok"], "settings.json"),
    ],
    sessions: &[
        Location::home(&["GROK_HOME"], &[".grok"], "sessions"),
        Location::home(&["GROK_HOME"], &[".grok"], "logs"),
    ],
    commands: &["grok"],
    cli_task: Some(|argv| {
        crate::brand::cli::flag(argv, &["-p", "--single"], |s| {
            matches!(s, "--model" | "-m" | "--cwd" | "--output-format")
        })
    }),
    ..Discovery::NONE
};
/// A Grok Bot session opens on its bot, the last part of its id
/// (`grok-bot:<account>:<bot>`).
fn bot_target(id: &str, _cwd: Option<&str>, _client: Option<&str>) -> Option<serde_json::Value> {
    let bot = id.strip_prefix("grok-bot:")?.rsplit(':').next()?;
    (!bot.is_empty()).then(|| serde_json::json!({"kind":"grok-bot-agent","id":bot}))
}

static BOT_DISCOVERY: Discovery = Discovery {
    storage: &[Location::app_data(&["Grok Bot"], "")],
    sessions: &[Location::app_data(&["Grok Bot"], "sand-client-persistence")],
    apps: &["Grok Bot"],
    bundles: &["com.anysphere.sand"],
    session_target: Some(bot_target),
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

pub static CLI: Agent = Agent {
    id: "grok-cli",
    name: "Grok CLI",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: Some("grok"),
    replies: None,
    acp: Some(&acp::ACP),
    turns: Some(&transcript::TURNS),
    items: Some(&transcript::ITEMS),
    sources: crate::everywhere(&CLI_SOURCES),
    discovery: &CLI_DISCOVERY,
};

pub static BOT: Agent = Agent {
    id: "grok-bot",
    name: "Grok Bot",
    sessions: Some(&SESSIONS),
    hooks: None,
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: PerOs {
        macos: Support::Verified(&BOT_SOURCES),
        windows: Support::Verified(&BOT_SOURCES),
        linux: Support::Unsupported("Grok Bot's cache location on Linux is not known yet"),
    },
    discovery: &BOT_DISCOVERY,
};

#[cfg(test)]
mod sign_in_tests;
