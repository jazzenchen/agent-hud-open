//! Whether other agents may message a brand's sessions, wake them or start
//! one, through Agent HUD. Every brand that can take them does, by default
//! (owner, 2026-12-05). A brand whose vendor's terms limit this, or do not
//! say, names a switch (`Brand::agents`) on its own page, with a line on
//! what the vendor asks: on like the rest, and the person's to turn off.
//! There is no switch for all of them.
//!
//! What the person had chosen before this rule is kept (`EARLIER`): where
//! the earlier switch for every agent was off, nothing is opened by an
//! update. A brand's own switch turned on opens that brand, and one step
//! (`OPEN`) opens the rest.
use super::{by_id, SWITCHES};
use serde_json::Value;

/// The setting that keeps the earlier switch for every agent as it stood
/// when this rule came: "on" or "off"; none on a new installation, and
/// none once the person opened what "off" kept closed.
pub const EARLIER: &str = "agentMessagesEarlier";
/// What `set_agent_switch` is asked to turn on to open the brands with no
/// switch of their own, where the earlier switch was off.
pub const OPEN: &str = "agentMessages.open";

/// Whether other agents may use `agent` (an agent's id), by the saved
/// `settings`: its own switch as the person left it, else on unless the
/// earlier switch for every agent was off.
pub fn allowed(agent: &str, settings: &Value) -> bool {
    let own = by_id(agent)
        .and_then(|brand| brand.agents)
        .and_then(|switch| settings[SWITCHES][switch.id].as_bool());
    own.unwrap_or(settings[EARLIER] != "off")
}

/// Whether any agent takes another's messages: the tools are there at all.
pub fn any_allowed(settings: &Value) -> bool {
    crate::ALL.iter().any(|agent| allowed(agent.id, settings))
}

/// Whether the brands with no switch are kept closed by the earlier
/// switch: Settings then says so in a line, with a way to open them.
pub fn kept_closed(settings: &Value) -> bool {
    settings[EARLIER] == "off"
}

/// The value of `EARLIER` for settings saved before it: what the earlier
/// switch (`agentMessages`) said.
pub fn earlier_of(saved: &Value) -> &'static str {
    if saved["agentMessages"] == true {
        "on"
    } else {
        "off"
    }
}
