//! ZCode as a brand: its desktop app, through its hooks.
//!
//! The GLM Coding Plan's terms keep its quota for the supported tools, of
//! which ZCode is one, and do not speak of a prompt its hook hands in.
use crate::brand::hooked::{agents_switch, FILES, FITTINGS_WITH_TOOLS, STOP_ASK};
use crate::brand::{Brand, Engine, Kind, Sessions, Switch};

pub static AGENTS: Switch = agents_switch!(
    "zcode.agents",
    "ZCode",
    unclear,
    Some("https://docs.z.ai/legal-agreement/subscription-terms.md")
);

pub static BRAND: Brand = Brand {
    id: "zcode",
    name: "ZCode",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "zcode",
        name: "ZCode",
        found: &super::DISCOVERY,
        ways: &[&STOP_ASK, &FILES],
        fittings: FITTINGS_WITH_TOOLS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["zcode"],
};
