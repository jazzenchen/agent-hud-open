//! DeepSeek as a brand: the Harness desktop app and its command line
//! (`dsh`), which run one host and keep one store of sessions. Settings
//! lists them under one id, as it always has.
//!
//! Everything goes through Agent HUD's plugin in the Harness host. DeepSeek's
//! terms for Harness (2026-09-20) let the person install third-party
//! plugins, MCP servers and hooks at their own risk, so every way is on,
//! messages from other agents too, with no switch. It is not driven over
//! ACP (owner, 2026-12-05).
use crate::brand::{Brand, Can::*, Engine, Fit, Fitting, Kind, Means, OptionKind, Sessions, Way};
use crate::Discovery;

/// Agent HUD's plugin in the Harness host: the session's own queue, a steer
/// into the turn in progress, a stop of that turn (the session controller's
/// `cancel`, in every Harness 0.2), a new session, its model, its questions
/// and approvals, and what it is doing.
static PLUGIN: Way = Way::new(
    Means::Plugin,
    &[
        TurnEnd, Idle, Start, Answer, Steer, Stop, Model, StartModel, Status,
    ],
)
.options(&[
    OptionKind::Enqueue,
    OptionKind::StartEffort,
    OptionKind::RegisterProject,
]);
/// The sessions the host writes.
static FILES: Way = Way::new(Means::Files, &[Status]);

pub static DESKTOP_FOUND: Discovery = Discovery {
    apps: &["DeepSeek", "DeepSeek Harness"],
    ..Discovery::NONE
};
pub static CLI_FOUND: Discovery = Discovery {
    commands: &["dsh"],
    ..Discovery::NONE
};

/// One `~/.dsh` holds the plugin and the HUD tools for both.
const FITTINGS: &[Fit] = &[
    Fit::everywhere(Fitting::Plugin),
    Fit::everywhere(Fitting::Tools),
];

pub static BRAND: Brand = Brand {
    id: "deepseek",
    name: "DeepSeek",
    engines: &[
        Engine {
            kind: Kind::Desktop,
            id: "deepseek",
            name: "DeepSeek Harness",
            found: &DESKTOP_FOUND,
            ways: &[&PLUGIN, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Cli,
            id: "deepseek",
            name: "dsh",
            found: &CLI_FOUND,
            ways: &[&PLUGIN, &FILES],
            fittings: FITTINGS,
        },
    ],
    sessions: Sessions::Shared,
    agents: None,
    quota: &["deepseek"],
};
