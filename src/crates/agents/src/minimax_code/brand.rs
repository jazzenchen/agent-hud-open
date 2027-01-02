//! MiniMax Code as a brand: its desktop app and its command line, known
//! by their installation, local usage and account.
use crate::brand::{Brand, Can, Engine, Kind, Means, Sessions, Way};
use crate::Os;

/// The person's own message into an idle session, by hand. Nothing queues:
/// the composer takes no send during a turn, and a busy session refuses one
/// at its driver (`workspace()`), so the way only hands an idle session a
/// message and Settings shows the idle way alone.
const MANUAL_SEND: &[&Way] = &[&Way::new(Means::Acp, &[Can::Idle])
    .on(&[Os::Windows])
    .from_version(super::acp::OLDEST)
    .for_the_person()];

pub static BRAND: Brand = Brand {
    id: "minimax-code",
    name: "MiniMax Code",
    engines: &[
        Engine {
            kind: Kind::Desktop,
            id: "minimax-code",
            name: "MiniMax Code",
            found: &super::DISCOVERY,
            ways: MANUAL_SEND,
            fittings: &[],
        },
        Engine {
            kind: Kind::Cli,
            id: "minimax-code",
            name: "mcode",
            found: &super::DISCOVERY,
            ways: MANUAL_SEND,
            fittings: &[],
        },
    ],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["minimax-code"],
};
