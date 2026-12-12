//! Personal Muse as a brand: one cloud session, reached through the
//! bridge folder it maintains on this computer. The observer way is the
//! shape of it — a mailbox the session itself claims from, idle or not —
//! and nobody starts a session: there is only the one.
use crate::brand::{Brand, Can::*, Engine, Kind, Means, Sessions, Way};

/// The bridge mailbox: a message waits in the inbox folder until the
/// agent claims it, at a turn's end or while it is idle alike.
static BRIDGE: Way = Way::new(Means::Observer, &[TurnEnd, Idle, Status]);

pub static BRAND: Brand = Brand {
    id: "muse",
    name: "Muse",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "muse",
        name: "Muse",
        found: &super::DISCOVERY,
        ways: &[&BRIDGE],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["muse"],
};
