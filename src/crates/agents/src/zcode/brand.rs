//! ZCode as a brand: its desktop app, through its hooks.
//!
//! The GLM Coding Plan's terms keep its quota for the supported tools, of
//! which ZCode is one, and do not speak of a prompt its hook hands in.
use crate::brand::hooked::{agents_switch, FILES};
use crate::brand::{Brand, Can::*, Engine, Fit, Fitting, Kind, Means, Sessions, Switch, Way};

/// ZCode's hooks, which launch from its `process` runner on Windows too, so
/// they are there on every system.
static ZCODE_HOOKS: Way = Way::new(Means::Hooks, &[TurnEnd, Answer, Status])
    .options(&[crate::brand::OptionKind::Enqueue]);

pub static AGENTS: Switch = agents_switch!(
    "zcode.agents",
    "ZCode",
    unclear,
    Some("https://docs.z.ai/legal-agreement/subscription-terms.md")
);

/// Agent HUD's hooks and its HUD tools in ZCode, on every system: its hooks
/// launch from `process` handlers on Windows.
const ZCODE_FITTINGS: &[Fit] = &[
    Fit::everywhere(Fitting::Hooks),
    Fit::everywhere(Fitting::Tools),
];

pub static BRAND: Brand = Brand {
    id: "zcode",
    name: "ZCode",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "zcode",
        name: "ZCode",
        found: &super::DISCOVERY,
        ways: &[&ZCODE_HOOKS, &FILES],
        fittings: ZCODE_FITTINGS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["zcode"],
};
