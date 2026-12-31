//! Qoder, Qoder CN and QoderWork as brands. Qoder and Qoder CN are an IDE
//! and a command line that keep their sessions apart; QoderWork is a
//! desktop app.
//!
//! Qoder's own messaging between sessions sends only when the person asks
//! or to answer a question, which says nothing of another program's. Qoder
//! CN's service agreement sets conditions for commercial use built on it.
//! No terms of QoderWork's own were found, so it goes by the strictest.
use crate::brand::hooked::{agents_switch, FILES};
use crate::brand::{
    Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Switch, Way, POSIX,
};

/// Their stop hook and permission hook, which launch as a command with its
/// arguments on Windows, so they are there on every system.
static HOOKS: Way = Way::new(Means::Hooks, &[TurnEnd, Answer, Status])
    .options(&[crate::brand::OptionKind::Enqueue]);
/// The command line's hook that waits in the session and hands a message
/// over while it is idle. Agent HUD's waiter stands only beside a terminal,
/// which it does not tell on Windows yet, so there it leaves at once.
static CLI_IDLE: Way = Way::new(Means::Hooks, &[Idle]).on(POSIX);
/// Agent HUD's hooks, on every system.
const FITTINGS: &[Fit] = &[Fit::everywhere(Fitting::Hooks)];
/// Those, and the HUD tools as an MCP server.
const FITTINGS_WITH_TOOLS: &[Fit] = &[
    Fit::everywhere(Fitting::Hooks),
    Fit::everywhere(Fitting::Tools),
];

pub static AGENTS: Switch = agents_switch!(
    "qoder.agents",
    "Qoder",
    unclear,
    Some("https://docs.qoder.com/cli/cross-session-messaging")
);
pub static AGENTS_CN: Switch = agents_switch!(
    "qoder-cn.agents",
    "Qoder CN",
    unclear,
    Some("https://terms.alicdn.com/legal-agreement/terms/c_platform_service_agreement/20231023213402278/20231023213402278.html")
);
pub static AGENTS_WORK: Switch = agents_switch!("qoder-work.agents", "QoderWork", limited, None);

pub static BRAND: Brand = Brand {
    id: "qoder",
    name: "Qoder",
    engines: &[
        Engine {
            kind: Kind::Ide,
            id: "qoder",
            name: "Qoder",
            found: &super::QODER_DISCOVERY,
            ways: &[&HOOKS, &FILES],
            fittings: FITTINGS_WITH_TOOLS,
        },
        Engine {
            kind: Kind::Cli,
            id: "qoder",
            name: "Qoder CLI",
            found: &super::QODER_DISCOVERY,
            ways: &[&HOOKS, &CLI_IDLE, &FILES],
            fittings: FITTINGS_WITH_TOOLS,
        },
    ],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["qoder"],
};
pub static BRAND_CN: Brand = Brand {
    id: "qoder-cn",
    name: "Qoder CN",
    engines: &[
        Engine {
            kind: Kind::Ide,
            id: "qoder-cn",
            name: "Qoder CN",
            found: &super::QODER_CN_DISCOVERY,
            ways: &[&HOOKS, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Cli,
            id: "qoder-cn",
            name: "Qoder CN CLI",
            found: &super::QODER_CN_DISCOVERY,
            ways: &[&HOOKS, &CLI_IDLE, &FILES],
            fittings: FITTINGS,
        },
    ],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS_CN),
    quota: &["qoder-cn"],
};
pub static BRAND_WORK: Brand = Brand {
    id: "qoder-work",
    name: "QoderWork",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "qoder-work",
        name: "QoderWork",
        found: &super::QODER_WORK_DISCOVERY,
        ways: &[&HOOKS, &FILES],
        fittings: FITTINGS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS_WORK),
    quota: &["qoder-work"],
};
