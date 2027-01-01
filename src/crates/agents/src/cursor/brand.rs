//! Cursor as a brand: its IDE, through its hooks.
//!
//! Its hook document says a stop hook's follow-up message continues the
//! session; its terms and that document do not agree on automated use.
use crate::brand::hooked::{agents_switch, FILES};
use crate::brand::{Brand, Can, Engine, Fit, Fitting, Kind, Means, Sessions, Switch, Way};

/// Turn-end delivery only. Cursor's Windows runner pipes JSON through PowerShell.
static STOP: Way = Way::new(Means::Hooks, &[Can::TurnEnd, Can::Status])
    .options(&[crate::brand::OptionKind::Enqueue]);
const FITTINGS_WITH_TOOLS: &[Fit] = &[
    Fit::everywhere(Fitting::Hooks),
    Fit::everywhere(Fitting::Tools),
];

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
