//! Goose as a brand: its command line, which Agent HUD only reads. Its
//! hooks are described and launched nowhere yet (`goose::hooks`).
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "goose",
    name: "Goose",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "goose",
        name: "Goose",
        found: &super::DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};
