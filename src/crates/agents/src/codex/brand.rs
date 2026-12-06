//! Codex as a brand: the desktop app and the command line, which keep one
//! store of threads.
//!
//! A message tries the ways in this order, and only a way proven absent
//! before anything was written lets the next one have it (platform's
//! `delivery::codex`): the desktop app's own channel for a thread it has
//! open, a Codex in a terminal that has the thread loaded, then Codex's own
//! queue, through the shared daemon or a short-lived `codex app-server`.
//! It is not driven over ACP (owner, 2026-12-05).
//!
//! OpenAI's app-server document says local and open-source apps may keep
//! using the app-server with the person's sign-in, and that commercial or
//! hosted services were never allowed to; it names the app-server as the
//! way to build Codex into one's own product. So what the person does
//! through Agent HUD is on, with no switch. Whether that limit reaches
//! messages other agents send is not settled (read 2026-11-30,
//! docs/proposals/agent-message-policies.md): those have a switch of
//! Codex's own.
use crate::brand::{
    Asks, Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Switch, Way, POSIX,
};
use crate::l10n::tr;
use crate::Discovery;

/// The desktop app's own channel, for a thread it has open: it takes a
/// message and a start, and its IPC the answers to its requests. For a
/// thread it does not have open, Codex's queue wakes the thread in the app
/// (platform's `delivery::codex`), which is also how the desktop app alone,
/// where the person chose it, reaches such a thread. Nothing
/// outside the app steers or stops a turn it runs (tried 2026-12-03: no
/// route while the app holds the thread; a message runs after the turn).
static DESKTOP_APP: Way = Way::new(Means::DesktopApp, &[TurnEnd, Idle, Start, Answer]);
/// A Codex in a terminal that has the thread loaded: the only one that
/// takes a model with a message, and that stops a turn.
static TERMINAL: Way =
    Way::new(Means::Terminal, &[TurnEnd, Idle, Start, Steer, Stop, Model]).on(POSIX);
/// The shared CLI daemon: Codex's queue, and a new thread in the model
/// named for it, with the approval policy and sandbox it is given.
static DAEMON: Way = Way::new(Means::Daemon, &[TurnEnd, Idle, Start, StartModel])
    .on(POSIX)
    .asks(Asks::Told);
/// Codex's queue through a short-lived `codex app-server`, when nothing
/// else answers.
static QUEUE: Way = Way::new(Means::Queue, &[TurnEnd, Idle, Start]);
/// Its hooks: permission requests, and what a session is doing.
static HOOKS: Way = Way::new(Means::Hooks, &[Answer, Status]);
/// The rollouts both engines write.
static FILES: Way = Way::new(Means::Files, &[Status]);

pub static CLI_FOUND: Discovery = Discovery {
    commands: &["codex"],
    ..Discovery::NONE
};
pub static DESKTOP_FOUND: Discovery = Discovery {
    apps: &["Codex", "ChatGPT"],
    bundles: &["com.openai.codex"],
    ..Discovery::NONE
};

/// Both engines read one `~/.codex`, so each fitting is there once.
const FITTINGS: &[Fit] = &[
    Fit::everywhere(Fitting::Hooks),
    Fit::everywhere(Fitting::Tools),
];

/// Other agents messaging Codex's threads, or starting one.
pub static AGENTS: Switch = Switch {
    id: "codex.agents",
    name: || tr!("Let other agents message Codex"),
    line: || {
        tr!("OpenAI lets local apps use Codex's app-server with your sign-in, and says commercial services may not. Whether that covers this is not settled.")
    },
    source: Some("https://learn.chatgpt.com/docs/app-server"),
};

pub static BRAND: Brand = Brand {
    id: "codex",
    name: "Codex",
    engines: &[
        Engine {
            kind: Kind::Desktop,
            id: crate::split::CODEX_DESKTOP,
            name: "Codex Desktop",
            found: &DESKTOP_FOUND,
            ways: &[&DESKTOP_APP, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Cli,
            id: "codex",
            name: "Codex CLI",
            found: &CLI_FOUND,
            ways: &[&TERMINAL, &DAEMON, &QUEUE, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
    ],
    sessions: Sessions::Shared,
    agents: Some(&AGENTS),
    quota: &["codex"],
};
