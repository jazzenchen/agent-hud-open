//! Devin as a brand: its command line. Agent HUD reads its sessions and
//! answers its permission requests.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "devin",
    name: "Devin",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "devin",
        name: "Devin",
        found: &super::DISCOVERY,
        ways: &[&read::ASK, &read::FILES],
        fittings: read::HOOKS,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["devin"],
};
