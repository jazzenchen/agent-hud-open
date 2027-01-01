//! Kimi Code as a brand: its desktop app and its command line, which keep
//! one store of sessions.
//!
//! A message waits for the session's own stop hook, which hands it over
//! when a turn ends. An idle session, and a new one, go through Kimi's own
//! KAP server, which the desktop app or `kimi web` runs while the person
//! has it open: Kimi's guide for other agents names KAP as the way for
//! them to work with a local Kimi Code, so it is on with no switch, and
//! Agent HUD never starts Kimi Code for it. It is not driven over ACP
//! (owner, 2026-12-05).
//!
//! Kimi's community guidelines keep a subscription for personal
//! interactive use and do not say whether turns another agent starts count
//! as that, so messages from other agents have a switch of Kimi's own.
use crate::brand::{
    Brand, Can::*, Engine, Fit, Fitting, Kind, Means, OptionKind, Sessions, Switch, Way, POSIX,
};
use crate::l10n::tr;
use crate::Discovery;

/// Kimi's KAP server: into an idle session of either engine, and a new one.
static KAP: Way = Way::new(Means::Kap, &[Idle, Start]);
/// CLI-only hosts that have an ACP driver instead of the KAP driver.
/// Installing a KAP driver rules this out, even if its server is down.
static CLI_ACP: Way = Way::new(Means::Acp, &[Start, StartModel])
    .options(&[OptionKind::Permission, OptionKind::StartEffort]);
/// Its stop hook, which hands a waiting message over when a turn ends.
static HOOKS: Way = Way::new(Means::Hooks, &[TurnEnd, Status])
    .on(POSIX)
    .options(&[crate::brand::OptionKind::Enqueue]);
/// The sessions both engines keep in `.kimi-code`.
static FILES: Way = Way::new(Means::Files, &[Status]);

// Both keep their sessions in `.kimi-code`, which says nothing of either.
pub static CLI_FOUND: Discovery = Discovery {
    commands: &["kimi"],
    cli_task: Some(|argv| {
        crate::brand::cli::flag(argv, &["-p", "--prompt"], |s| {
            matches!(
                s,
                "--model"
                    | "-m"
                    | "--work-dir"
                    | "-w"
                    | "--agent"
                    | "--config"
                    | "--session"
                    | "--output-format"
                    | "--input-format"
            )
        })
    }),
    ..Discovery::NONE
};
/// Known on macOS only: no app's name to look for elsewhere.
pub static DESKTOP_FOUND: Discovery = Discovery {
    bundles: &[super::process::DESKTOP_BUNDLE],
    ..Discovery::NONE
};

const FITTINGS: &[Fit] = &[
    Fit {
        what: Fitting::Hooks,
        os: POSIX,
    },
    Fit::everywhere(Fitting::Tools),
];

/// Other agents messaging Kimi Code's sessions, or starting one.
pub static AGENTS: Switch = Switch {
    id: "kimi.agents",
    name: || tr!("Let other agents message Kimi Code"),
    line: || {
        tr!("Kimi documents KAP for other agents to work with your Kimi Code, and keeps subscriptions for personal interactive use. It does not say whether this counts.")
    },
    source: Some(super::kap::GUIDELINES),
};

pub static BRAND: Brand = Brand {
    id: "kimi",
    name: "Kimi",
    engines: &[
        Engine {
            kind: Kind::Desktop,
            id: crate::split::KIMI_DESKTOP,
            name: "Kimi Code Desktop",
            found: &DESKTOP_FOUND,
            ways: &[&KAP, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Cli,
            id: "kimi",
            name: "Kimi Code CLI",
            found: &CLI_FOUND,
            ways: &[&KAP, &CLI_ACP, &HOOKS, &FILES],
            fittings: FITTINGS,
        },
    ],
    sessions: Sessions::Shared,
    agents: Some(&AGENTS),
    quota: &["kimi"],
};
