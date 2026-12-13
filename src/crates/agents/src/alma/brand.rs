//! Alma as a brand: its desktop app, which Agent HUD only reads. Alma keeps
//! its conversations in one database and reports nothing through hooks.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "alma",
    name: "Alma",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "alma",
        name: "Alma",
        found: &super::DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};
