//! Claude as a brand: the desktop app and the command line, which keep one
//! store of sessions.
//!
//! What Agent HUD does for the person here goes through Claude Code's own
//! settings and commands: its hooks, a plugin it installs itself, and the
//! person's own unmodified `claude`, which Anthropic's legal and compliance
//! page leaves to them. So every way is on, with no switch. It is not
//! driven over ACP (owner, 2026-12-05).
//!
//! Messages from other agents have a switch of Claude's own, on by default. Anthropic's consumer
//! terms (in force 2025-10-08) forbid automated access unless expressly
//! permitted, while Claude Code's plugin and cross-session documents
//! describe a plugin submitting a prompt to an idle session; whether those
//! count as the permission is not settled (read 2026-11-30,
//! docs/proposals/agent-message-policies.md).
use crate::brand::{
    Asks, Brand, Can::*, Engine, Fit, Fitting, Kind, Means, OptionKind, Sessions, Switch, Way,
};
use crate::l10n::tr;
use crate::{Discovery, Location};

/// Agent HUD's plugin, loaded in a session of either engine: it submits a
/// message once the session is idle, after running Claude Code's own
/// `/model` and `/effort` where the message names a model or thinking level,
/// or puts it into the turn in progress (from Claude Code 2.1.333, which the
/// plugin in the session says of itself).
pub static PLUGIN: Way = Way::new(Means::Plugin, &[TurnEnd, Idle, Steer, Stop, Model]).options(&[
    OptionKind::Enqueue,
    OptionKind::Effort,
    OptionKind::Slash,
]);
/// A live stream-json session. Background jobs still use PLUGIN.
pub static MANAGED: Way = Way::new(Means::Run, &[TurnEnd, Idle, Steer, Stop, Model])
    .options(&[OptionKind::Enqueue, OptionKind::Effort])
    .from_version("2.1.353");
/// A background job of the command line: a new session, in the model named
/// for it, and in the permission mode it is given (`--permission-mode`).
static RUN: Way = Way::new(Means::Run, &[Start, StartModel])
    .managed_start(&MANAGED)
    .options(&[OptionKind::StartEffort, OptionKind::DesktopHandoff])
    .asks(Asks::Told);
/// Its hooks: permission requests, and a session that waits for the person.
static HOOKS: Way = Way::new(Means::Hooks, &[Answer, Status]);
/// The session logs both engines write.
static FILES: Way = Way::new(Means::Files, &[Status]);

pub static CLI_FOUND: Discovery = Discovery {
    storage: &[Location::home(&[], &[".local/share/claude"], "versions")],
    commands: &["claude"],
    cli_task: Some(super::process::task),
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

/// Other agents messaging Claude's sessions, or starting one.
pub static AGENTS: Switch = Switch {
    id: "claude.agents",
    name: || tr!("Let other agents message Claude"),
    line: || {
        tr!("Anthropic's terms limit automated use of a subscription, while Claude Code's plugin documents describe this. Whether it is allowed is not settled.")
    },
    source: Some("https://www.anthropic.com/legal/consumer-terms"),
};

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
    agents: Some(&AGENTS),
    quota: &["claude"],
};
