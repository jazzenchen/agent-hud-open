//! Whether other agents may message a brand's sessions, wake them or start
//! one, through Agent HUD. Every brand that can take them does, by default
//! (owner, 2026-12-05). A brand whose vendor's terms limit this, or do not
//! say, names a switch (`Brand::agents`) on its own page, with a line on
//! what the vendor asks: on like the rest, and the person's to turn off.
//! There is no switch for all of them: the one there was before 0.7.5, off
//! by default, closes nothing, whatever the settings still say of it (owner,
//! 2026-12-07). A brand with no switch would have no way to be opened.
use super::{by_id, SWITCHES};
use serde_json::Value;

/// Whether other agents may use `agent` (an agent's id), by the saved
/// `settings`: its own switch as the person left it, else on.
pub fn allowed(agent: &str, settings: &Value) -> bool {
    let own = by_id(agent)
        .and_then(|brand| brand.agents)
        .and_then(|switch| settings[SWITCHES][switch.id].as_bool());
    own.unwrap_or(true)
}

/// Whether any agent takes another's messages: the tools are there at all.
pub fn any_allowed(settings: &Value) -> bool {
    crate::ALL.iter().any(|agent| allowed(agent.id, settings))
}
