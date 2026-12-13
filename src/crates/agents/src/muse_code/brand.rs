//! Muse Code as a brand: its command line, through its Claude-shaped
//! hooks and a headless run.
//!
//! A message waits for the session's stop hook, which hands it over when a
//! turn ends, so an idle session takes one only after its next turn. A new
//! session is a `muse exec` run. Muse Code's terms do not say whether
//! another agent may message its sessions, so it has the usual switch, on
//! from the start. None of this is verified on a real machine yet.
use crate::brand::hooked::{agents_switch, FILES, FITTINGS_WITH_TOOLS, STOP};
use crate::brand::{Brand, Can::*, Engine, Kind, Means, Sessions, Switch, Way};

/// A headless run that starts a session with its first message.
static RUN: Way = Way::new(Means::Run, &[Start]);

pub static AGENTS: Switch = agents_switch!(
    "muse-code.agents",
    "Muse Code",
    unclear,
    Some("https://dev.meta.ai/docs/muse-code/")
);

pub static BRAND: Brand = Brand {
    id: "muse-code",
    name: "Muse Code",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "muse-code",
        name: "Muse Code",
        found: &super::DISCOVERY,
        ways: &[&STOP, &RUN, &FILES],
        fittings: FITTINGS_WITH_TOOLS,
    }],
    sessions: Sessions::Apart,
    agents: Some(&AGENTS),
    quota: &["muse-code"],
};
