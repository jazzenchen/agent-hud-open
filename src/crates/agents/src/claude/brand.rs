//! Claude as a brand: the desktop app and the command line, which keep one
//! store of sessions.
//!
//! Anthropic's terms set no limit on what Agent HUD does here: it installs
//! hooks and a plugin through Claude Code's own settings and commands, and
//! runs the person's own unmodified `claude`. So every way is on, with no
//! switch. It is not driven over ACP (owner, 2026-12-05).
use crate::brand::{Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Way};
use crate::{Discovery, Location};

/// Agent HUD's plugin, loaded in a session of either engine: it submits a
/// message once the session is idle.
static PLUGIN: Way = Way::new(Means::Plugin, &[TurnEnd, Idle]);
/// A background job of the command line: a new session, in the model named
/// for it.
static RUN: Way = Way::new(Means::Run, &[Start, StartModel]);
/// Its hooks: permission requests, and a session that waits for the person.
static HOOKS: Way = Way::new(Means::Hooks, &[Answer, Status]);
/// The session logs both engines write.
static FILES: Way = Way::new(Means::Files, &[Status]);

pub static CLI_FOUND: Discovery = Discovery {
    storage: &[Location::home(&[], &[".local/share/claude"], "versions")],
    commands: &["claude"],
    ..Discovery::NONE
};
pub static DESKTOP_FOUND: Discovery = Discovery {
    storage: &[Location::app_data(&["Claude"], "claude-code")],
    apps: &["Claude"],
    ..Discovery::NONE
};

/// Both engines read one settings folder, so each fitting is there once
/// for the two of them.
const FITTINGS: &[Fit] = &[
    Fit::everywhere(Fitting::Hooks),
    Fit::everywhere(Fitting::Plugin),
    Fit::everywhere(Fitting::Tools),
];

pub static BRAND: Brand = Brand {
    id: "claude",
    name: "Claude",
    // A new session is the command line's alone; the desktop app comes
    // first for a session nobody can place.
    engines: &[
        Engine {
            kind: Kind::Desktop,
            id: crate::split::CLAUDE_DESKTOP,
            name: "Claude Desktop",
            found: &DESKTOP_FOUND,
            ways: &[&PLUGIN, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Cli,
            id: "claude",
            name: "Claude Code CLI",
            found: &CLI_FOUND,
            ways: &[&PLUGIN, &RUN, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
    ],
    sessions: Sessions::Shared,
    quota: &["claude"],
};
