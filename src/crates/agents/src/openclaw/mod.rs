//! OpenClaw.
pub mod brand;
pub mod transcript;

use crate::sessions::{said, Action, Answer, Cannot, Sessions};
use crate::Agent;
use crate::Discovery;
use crate::{Location, Profiles, Source};

static SOURCES: [Source; 1] = [Source {
    reads_as: "openclaw",
    location: Location {
        profiles: Some(Profiles::Beside(".openclaw-")),
        ..Location::home(
            &["OPENCLAW_STATE_DIR"],
            &[".openclaw", ".clawdbot"],
            "agents",
        )
    },
}];
static DISCOVERY: Discovery = Discovery {
    storage: &[Location {
        profiles: Some(Profiles::Beside(".openclaw-")),
        ..Location::home(
            &["OPENCLAW_STATE_DIR"],
            &[".openclaw", ".clawdbot"],
            "agents",
        )
    }],
    settings: &[
        Location {
            profiles: Some(Profiles::Beside(".openclaw-")),
            ..Location::home(
                &["OPENCLAW_STATE_DIR"],
                &[".openclaw", ".clawdbot"],
                "openclaw.json",
            )
        },
        Location {
            profiles: Some(Profiles::Beside(".openclaw-")),
            ..Location::home(
                &["OPENCLAW_STATE_DIR"],
                &[".openclaw", ".clawdbot"],
                "clawdbot.json",
            )
        },
    ],
    sessions: &[Location {
        profiles: Some(Profiles::Beside(".openclaw-")),
        ..Location::home(
            &["OPENCLAW_STATE_DIR"],
            &[".openclaw", ".clawdbot"],
            "agents",
        )
    }],
    commands: &["openclaw", "clawdbot"],
    ..Discovery::NONE
};

/// It renames the log of a session it starts over or deletes, and keeps it.
/// Its store was read in its source alone (v2026.12.10, v2026.8.1).
static SESSIONS: Sessions = Sessions {
    archived: Answer::List(
        "its store: `session_nodes.archived_at` in `openclaw-agent.sqlite`, before 2026.8 `archivedAt` in `sessions.json`",
    ),
    deleted: Answer::Log(
        "its log's name: `<id>.jsonl.deleted.<time>`, and `.reset.<time>` for the conversation before a reset",
    ),
    parent: said::NO_CHILDREN_FOUND,
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: Action::No(
        Cannot::NotYet,
        "its Gateway has `sessions.patch`, read in its source and not tried",
    ),
    take: said::NOT_TAKEN_OVER,
};

pub static AGENT: Agent = Agent {
    id: "openclaw",
    name: "OpenClaw",
    sessions: Some(&SESSIONS),
    hooks: None,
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
