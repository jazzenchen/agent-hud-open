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
mod desktop_worktrees;
mod engine_usage;
pub mod external_quota;
mod hooks;
pub mod jobs;
mod live;
pub mod plans;
pub mod process;
pub mod processes;
pub mod project_origin;
mod quota_ways;
mod quota_windows;
mod read_file;
mod registry_file;
pub mod routes;
pub mod shell_run;
pub mod started;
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
/// is listed, one whose log names the app is not, unless the log's start
/// says it is the command line's too (`shell_run`).
fn unnamed(client: Option<&str>) -> There {
    match in_app(client) {
        true => There::Unlisted,
        false => There::Listed,
    }
}

/// Whether a transcript's entry point names the desktop app.
fn in_app(entrypoint: Option<&str>) -> bool {
    matches!(
        entrypoint,
        Some("claude-desktop" | "claude-desktop-3p" | "local-agent")
    )
}

/// Claude Code archives nothing; its desktop app does, in its own list, and
/// takes an archive of a session that list names from one of its own sessions. A
/// session whose log names the app and that the list leaves out may have been
/// deleted there. On one Mac (2026-12-13) 309 such logs stood: 289 were last active
/// before the app's data folder, and its list with it, was made anew, so the
/// list never had them; 19 were runs from a shell of the app's (`shell_run`).
static SESSIONS: Sessions = Sessions {
    archived: Answer::List("the desktop app's `local_*.json`: `isArchived`, `archiveSetAtMs`"),
    deleted: said::DELETED_WITH_ITS_FILE,
    parent: Answer::Log("a sub-agent's lines name its session; the desktop app's `spawnedFrom` one it started, or a side chat"),
    unnamed: Some(unnamed),
    look: Some(shell_run::look),
    holder: Holder::Registry("`sessions/<pid>.json`, one for each running process"),
    archive: Action::Listed {
        client: crate::split::CLAUDE_DESKTOP,
        through: "Agent HUD's plugin in a session open in the desktop app: the app's own `archive_session` and `unarchive_session`",
    },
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
