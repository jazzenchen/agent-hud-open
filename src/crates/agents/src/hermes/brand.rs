//! Hermes as a brand: its command line. Agent HUD reads its sessions, and
//! its hooks report a turn's end.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "hermes",
    name: "Hermes",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "hermes",
        name: "Hermes",
        found: &super::DISCOVERY,
        ways: &[&read::REPORT, &read::FILES],
        fittings: read::HOOKS,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["hermes"],
};
