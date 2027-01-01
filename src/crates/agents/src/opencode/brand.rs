//! OpenCode as a brand: its command line, through Agent HUD's observer in it.
//!
//! The observer takes a message from its mailbox for the open session at
//! once, idle or not. A new session is a run of the command line, and the
//! person's to start: no other agent starts one. It is open-source, with no
//! terms that limit another agent's messages, so it has no switch.
//! Its quota is OpenCode Go's, read with its key.
use crate::brand::{Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Way};

/// Agent HUD's observer and its mailbox.
static OBSERVER: Way = Way::new(Means::Observer, &[TurnEnd, Idle, Status])
    .options(&[crate::brand::OptionKind::Enqueue]);
/// A run of the command line that starts a session, for the person alone.
static RUN: Way = Way::new(Means::Run, &[Start]).for_the_person();
/// The sessions it keeps on disk.
static FILES: Way = Way::new(Means::Files, &[Status]);

pub static BRAND: Brand = Brand {
    id: "opencode",
    name: "OpenCode",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "opencode",
        name: "OpenCode",
        found: &super::DISCOVERY,
        ways: &[&OBSERVER, &RUN, &FILES],
        fittings: &[
            Fit::everywhere(Fitting::Observer),
            Fit::everywhere(Fitting::Tools),
        ],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["opencode"],
};

/// Kilo Code, built on OpenCode: the observer only records its turns.
pub static KILO: Brand = Brand {
    id: "kilo",
    name: "Kilo Code",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "kilo",
        name: "Kilo Code",
        found: &super::KILO_DISCOVERY,
        ways: &[&crate::brand::read::OBSERVER, &crate::brand::read::FILES],
        fittings: crate::brand::read::OBSERVER_FIT,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};

/// MiMo Code, built on OpenCode: the observer only records its turns.
pub static MIMO_CODE: Brand = Brand {
    id: "mimocode",
    name: "MiMo Code",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "mimocode",
        name: "MiMo Code",
        found: &super::MIMO_CODE_DISCOVERY,
        ways: &[&crate::brand::read::OBSERVER, &crate::brand::read::FILES],
        fittings: crate::brand::read::OBSERVER_FIT,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};

/// TeleAgent, a desktop app Agent HUD only reads.
pub static TELEAGENT: Brand = Brand {
    id: "teleagent",
    name: "TeleAgent",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "teleagent",
        name: "TeleAgent",
        found: &super::TELEAGENT_DISCOVERY,
        ways: &[&crate::brand::read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};
