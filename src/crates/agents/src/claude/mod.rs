//! Claude Code.
pub mod account;
mod answer_box;
pub mod brand;
mod button_text;
mod desktop_ask;
mod desktop_index;
mod desktop_pace;
mod desktop_token;
mod desktop_usage;
mod engine_usage;
mod hooks;
pub mod jobs;
mod live;
pub mod plans;
pub mod process;
pub mod processes;
pub mod project_origin;
mod quota_ways;
mod quota_windows;
mod registry_file;
pub mod routes;
pub mod transcript;
mod usage;
mod usage_record;

use crate::sessions::{said, Action, Answer, Holder, Sessions, There};
use crate::Discovery;
use crate::{Agent, Replies};
use crate::{Location, Source};

/// The Claude desktop app's questions take their answers as words into the
/// session, through Agent HUD's Claude Code plugin.
pub static REPLIES: Replies = Replies {
    carrier: "Agent HUD's Claude Code plugin",
    setting: "claudeAnswers",
};

static SOURCES: [Source; 3] = [
    Source {
        reads_as: "claude",
        location: Location::home(&[], &[".claude"], "projects"),
    },
    Source {
        reads_as: "claude",
        location: Location::home(&[], &[".config/claude"], "projects"),
    },
    Source {
        reads_as: "claude",
        location: Location::named_by(&["CLAUDE_CONFIG_DIR"], "projects"),
    },
];
static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(&["CLAUDE_CONFIG_DIR"], &[".claude"], ""),
        Location::home(&[], &[".config/claude"], ""),
        Location::app_data(&["Claude"], "claude-code"),
        Location::home(&[], &[".local/share/claude"], "versions"),
    ],
    settings: &[
        routes::SETTINGS[0],
        Location::home(&["CLAUDE_CONFIG_DIR"], &[".claude"], ".credentials.json"),
        Location::home(&[], &[""], ".claude.json"),
    ],
    commands: &["claude"],
    apps: &["Claude"],
    ..Discovery::NONE
};

/// A session the desktop app's list does not name: one of the command line's
/// is listed, one that ran in the app cannot be told.
fn unnamed(client: Option<&str>) -> There {
    match client {
        Some("claude-desktop" | "claude-desktop-3p" | "local-agent") => There::CannotTell,
        _ => There::Listed,
    }
}

/// Claude Code archives nothing; its desktop app does, in its own list, and a
/// session its log says ran there that the list leaves out cannot be told: the
/// app takes a deleted session's log away as a rule, and about 300 such logs
/// stood on one Mac, most from one month (2026-12-13).
static SESSIONS: Sessions = Sessions {
    archived: Answer::List("the desktop app's `local_*.json`: `isArchived`, `archiveSetAtMs`"),
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: Answer::Log("a sub-agent's lines name its session; the desktop app's `spawnedFrom` one it started, or a side chat"),
    unnamed: Some(unnamed),
    holder: Holder::Registry("`sessions/<pid>.json`, one for each running process"),
    archive: said::NO_WAY_TO_ARCHIVE,
    take: Action::Takes("a background job of Claude Code's own"),
};

pub static AGENT: Agent = Agent {
    id: "claude",
    name: "Claude Code",
    sessions: Some(&SESSIONS),
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: Some("claude"),
    replies: Some(&REPLIES),
    acp: None,
    turns: Some(&transcript::TURNS),
    items: Some(&transcript::ITEMS),
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};
