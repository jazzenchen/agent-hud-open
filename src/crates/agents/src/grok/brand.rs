//! Grok CLI and Grok Bot as brands, both only read.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static CLI: Brand = Brand {
    id: "grok-cli",
    name: "Grok CLI",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "grok-cli",
        name: "Grok CLI",
        found: &super::CLI_DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["grok-cli"],
};

pub static BOT: Brand = Brand {
    id: "grok-bot",
    name: "Grok Bot",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "grok-bot",
        name: "Grok Bot",
        found: &super::BOT_DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["grok-bot"],
};
