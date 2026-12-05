//! OpenClaw as a brand: its command line, which Agent HUD only reads.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "openclaw",
    name: "OpenClaw",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "openclaw",
        name: "OpenClaw",
        found: &super::DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};
