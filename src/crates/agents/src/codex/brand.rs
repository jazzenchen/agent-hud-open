//! Codex as a brand: the desktop app and the command line, which keep one
//! store of threads.
//!
//! A message goes one way: into Codex's queue (`thread/queue/add`, through
//! a short-lived `codex app-server`), a store every Codex on the computer
//! shares. Whichever Codex holds the thread, the desktop app, a terminal's
//! Codex or another app's, runs it as a new turn once the thread is idle.
//! On a computer without the desktop app, a thread nothing holds runs it
//! in `codex exec resume` instead (platform's `delivery::codex`). Nothing
//! in this queue controls a running turn. The managed writer below can
//! control only its own turns. It is not driven over ACP (owner, 2026-12-05).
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
    Asks, Brand, Can::*, Engine, Fit, Fitting, Kind, Means, OptionKind, Sessions, Switch, Way,
};
use crate::l10n::tr;
use crate::Discovery;

/// The oldest Codex that runs what another process queued for a thread it
/// holds: from 0.149.0 every app-server holding threads looks at the shared
/// queue every 10 s and runs what waits there. 0.148 takes
/// `thread/queue/add` but never looks again; older ones have no queue.
pub const QUEUE_FROM: &str = "0.149.0";
/// Codex's queue, written by the copy of Codex the desktop app carries,
/// which is always new enough; the app runs it. A new thread starts with
/// the approval policy and sandbox its permission level names.
/// Model and effort require a live shared server to run the first turn directly.
static APP_QUEUE: Way = Way::new(Means::Queue, &[TurnEnd, Idle, Start, StartModel])
    .options(&[
        OptionKind::StartEffort,
        OptionKind::RegisterProject,
        OptionKind::StartTurn,
        OptionKind::Enqueue,
    ])
    .asks(Asks::Told);
/// Codex's queue, written by the person's own Codex.
static QUEUE: Way = Way::new(Means::Queue, &[TurnEnd, Idle, Start, StartModel])
    .managed_start(&MANAGED)
    .options(&[
        OptionKind::StartEffort,
        OptionKind::RegisterProject,
        OptionKind::StartTurn,
        OptionKind::Enqueue,
    ])
    .from_version(QUEUE_FROM)
    .asks(Asks::Told);
/// Only the app-server running this exact turn accepts its controls.
pub static MANAGED: Way = Way::new(Means::Run, &[TurnEnd, Idle, Steer, Stop, Model, Answer])
    .options(&[
        OptionKind::Effort,
        OptionKind::Permission,
        OptionKind::AsyncReply,
        OptionKind::ComputerUse,
    ]);
/// Its hooks: permission requests, and what a session is doing.
static HOOKS: Way = Way::new(Means::Hooks, &[Answer, Status]);
/// The rollouts both engines write.
static FILES: Way = Way::new(Means::Files, &[Status]);

pub static CLI_FOUND: Discovery = Discovery {
    commands: &[super::process::PROGRAM],
    cli_task: Some(super::process::task),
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

/// Host integration, separate from permission for other agents to send.
pub static SHARING: Switch = Switch {
    id: "codex.sharedAppServer",
    name: || tr!("Share the Codex Desktop app-server (experimental)"),
    line: || {
        tr!("Fully quit and reopen Codex Desktop to steer and stop turns from either app. Uses the local Codex daemon and a macOS login environment setting while Agent HUD is running. OpenAI does not document this desktop setting. Quitting Agent HUD leaves Codex running.")
    },
    source: Some("https://developers.openai.com/codex/app-server/"),
};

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
            ways: &[&APP_QUEUE, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Cli,
            id: "codex",
            name: "Codex CLI",
            found: &CLI_FOUND,
            ways: &[&QUEUE, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
    ],
    sessions: Sessions::Shared,
    agents: Some(&AGENTS),
    quota: &["codex"],
};
