//! Cursor as a brand: its IDE, through its hooks.
//!
//! Its hook document says a stop hook's follow-up message continues the
//! session; its terms and that document do not agree on automated use.
use crate::brand::hooked::{agents_switch, FILES, FITTINGS_WITH_TOOLS, STOP};
use crate::brand::{Brand, Engine, Kind, Sessions, Switch};

pub static AGENTS: Switch = agents_switch!(
    "cursor.agents",
    "Cursor",
    unclear,
    Some("https://cursor.com/docs/hooks")
);

pub static BRAND: Brand = Brand {
    id: "cursor",
    name: "Cursor",
    engines: &[Engine {
        kind: Kind::Ide,
        id: "cursor",
        name: "Cursor",
        found: &super::DISCOVERY,
        ways: &[&STOP, &FILES],
        fittings: FITTINGS_WITH_TOOLS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["cursor"],
};
