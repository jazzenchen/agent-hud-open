//! MiniMax Code as a brand: its desktop app and its command line, known
//! by their installation, local usage and account.
use crate::brand::{Brand, Can, Engine, Kind, Means, OptionKind, Sessions, Way};
use crate::Os;

/// The person's own message into an idle session, by hand. Dispatch asks
/// `TurnEnd` of an explicit enqueue, so the way names both: nothing waits
/// for a turn to end, and a busy session is left as it is.
const MANUAL_SEND: &[&Way] = &[&Way::new(Means::Acp, &[Can::Idle, Can::TurnEnd])
    .options(&[OptionKind::Enqueue])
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
