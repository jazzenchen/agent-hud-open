//! Pi as a brand: its command line, through Agent HUD's observer in it.
//!
//! The observer takes a message from its mailbox for the open session at
//! once, idle or not. A new session is a run of the command line, and the
//! person's to start: no other agent starts one. It is open-source, with no
//! terms that limit another agent's messages, so it has no switch.
//! Its ChatGPT sign-in is read as Codex's quota (`codex::pi_usage`), so it
//! has no quota of its own here.
use crate::brand::{Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Way};

/// Agent HUD's observer and its mailbox.
static OBSERVER: Way = Way::new(Means::Observer, &[TurnEnd, Idle, Status])
    .options(&[crate::brand::OptionKind::Enqueue]);
/// A run of the command line that starts a session, for the person alone.
static RUN: Way = Way::new(Means::Run, &[Start]).for_the_person();
/// The sessions it keeps on disk.
static FILES: Way = Way::new(Means::Files, &[Status]);

pub static BRAND: Brand = Brand {
    id: "pi",
    name: "Pi",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "pi",
        name: "Pi",
        found: &super::DISCOVERY,
        ways: &[&OBSERVER, &RUN, &FILES],
        fittings: &[
            Fit::everywhere(Fitting::Observer),
            Fit::everywhere(Fitting::Tools),
        ],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};

/// Oh My Pi, built on Pi: the observer only records its turns.
pub static OH_MY_PI: Brand = Brand {
    id: "omp",
    name: "Oh My Pi",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "omp",
        name: "Oh My Pi",
        found: &super::OH_MY_PI_DISCOVERY,
        ways: &[&crate::brand::read::OBSERVER, &crate::brand::read::FILES],
        fittings: crate::brand::read::OBSERVER_FIT,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};
