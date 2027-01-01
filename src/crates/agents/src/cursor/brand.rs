//! Cursor as a brand: its IDE, through its hooks.
//!
//! Its hook document says a stop hook's follow-up message continues the
//! session; its terms and that document do not agree on automated use.
use crate::brand::hooked::{agents_switch, FILES, FITTINGS_WITH_TOOLS, STOP};
use crate::brand::{Brand, Engine, Kind, Sessions, Switch, Way};

static WAYS: &[&Way] = &[&STOP, &FILES];

/// The Agents Window kept the Cursor hook contract and MCP profile.
pub(crate) const fn ide(
    id: &'static str,
    name: &'static str,
    found: &'static crate::Discovery,
) -> Engine {
    Engine {
        kind: Kind::Ide,
        id,
        name,
        found,
        ways: WAYS,
        fittings: FITTINGS_WITH_TOOLS,
    }
}

pub static AGENTS: Switch = agents_switch!(
    "cursor.agents",
    "Cursor",
    unclear,
    Some("https://cursor.com/docs/hooks")
);

pub static BRAND: Brand = Brand {
    id: "cursor",
    name: "Cursor",
    engines: &[ide("cursor", "Cursor", &super::DISCOVERY)],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["cursor"],
};
