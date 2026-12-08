//! MiniMax Code as a brand: its desktop app and its command line, known
//! by their installation and their account alone.
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "minimax-code",
    name: "MiniMax Code",
    engines: &[
        Engine {
            kind: Kind::Desktop,
            id: "minimax-code",
            name: "MiniMax Code",
            found: &super::DISCOVERY,
            ways: &[],
            fittings: &[],
        },
        Engine {
            kind: Kind::Cli,
            id: "minimax-code",
            name: "mcode",
            found: &super::DISCOVERY,
            ways: &[],
            fittings: &[],
        },
    ],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["minimax-code"],
};
