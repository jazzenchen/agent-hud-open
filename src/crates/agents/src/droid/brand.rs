//! Factory Droid as a brand: its command line. Agent HUD reads its
//! sessions and answers its permission requests.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "droid",
    name: "Factory Droid",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "droid",
        name: "Factory Droid",
        found: &super::DISCOVERY,
        ways: &[&read::ASK, &read::FILES],
        fittings: read::HOOKS,
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["droid"],
};
