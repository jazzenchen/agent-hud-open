//! Ark as a brand: its command line, known by its installation and its
//! account alone.
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "ark",
    name: "Ark",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "ark",
        name: "arkcli",
        found: &super::DISCOVERY,
        ways: &[],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["ark"],
};
