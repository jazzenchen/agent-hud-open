//! GitHub Copilot as a brand: its command line. Agent HUD reads its
//! sessions and answers its permission requests, on every system.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "copilot",
    name: "GitHub Copilot",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "copilot",
        name: "GitHub Copilot",
        found: &super::DISCOVERY,
        ways: &[&read::ASK_EVERYWHERE, &read::FILES],
        fittings: read::HOOKS_EVERYWHERE,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["copilot"],
};
