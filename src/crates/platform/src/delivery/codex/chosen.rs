//! Codex with one engine alone chosen by the person (agents
//! `brand::Choice`). With the command line alone, the desktop app is not
//! asked to run a message: a thread nothing holds runs it in `codex exec`
//! (`codex::hand`).

/// The kind of engine the person chose alone for Codex, where one is.
pub(in crate::delivery) fn pinned() -> Option<agent_hud_agents::brand::Kind> {
    crate::brand::chosen(&agent_hud_agents::codex::brand::BRAND).kind()
}
