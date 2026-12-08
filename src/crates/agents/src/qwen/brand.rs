//! Qwen Code as a brand: its command line. Agent HUD reads its sessions
//! and answers its permission requests.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "qwen",
    name: "Qwen Code",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "qwen",
        name: "Qwen Code",
        found: &super::DISCOVERY,
        ways: &[&read::ASK, &read::FILES],
        fittings: read::HOOKS,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};
