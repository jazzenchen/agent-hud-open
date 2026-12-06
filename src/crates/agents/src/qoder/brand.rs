//! Qoder, Qoder CN and QoderWork as brands. Qoder and Qoder CN are an IDE
//! and a command line that keep their sessions apart; QoderWork is a
//! desktop app.
//!
//! Qoder's own messaging between sessions sends only when the person asks
//! or to answer a question, which says nothing of another program's. Qoder
//! CN's service agreement sets conditions for commercial use built on it.
//! No terms of QoderWork's own were found, so it goes by the strictest.
use crate::brand::hooked::{agents_switch, FILES, FITTINGS, FITTINGS_WITH_TOOLS, STOP_ASK};
use crate::brand::{Brand, Can::*, Engine, Kind, Means, Sessions, Switch, Way, POSIX};

/// The command line's hooks: beside the stop hook and the permission hook,
/// one that waits in the session and hands a message over while it is idle.
static CLI_HOOKS: Way = Way::new(Means::Hooks, &[TurnEnd, Idle, Answer, Status]).on(POSIX);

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
            ways: &[&STOP_ASK, &FILES],
            fittings: FITTINGS_WITH_TOOLS,
        },
        Engine {
            kind: Kind::Cli,
            id: "qoder",
            name: "Qoder CLI",
            found: &super::QODER_DISCOVERY,
            ways: &[&CLI_HOOKS, &FILES],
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
            ways: &[&STOP_ASK, &FILES],
            fittings: FITTINGS,
        },
        Engine {
            kind: Kind::Cli,
            id: "qoder-cn",
            name: "Qoder CN CLI",
            found: &super::QODER_CN_DISCOVERY,
            ways: &[&CLI_HOOKS, &FILES],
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
        ways: &[&STOP_ASK, &FILES],
        fittings: FITTINGS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS_WORK),
    quota: &["qoder-work"],
};
