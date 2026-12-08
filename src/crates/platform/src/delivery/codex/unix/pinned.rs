//! Codex on macOS and Linux with the desktop app alone chosen.
use super::Failure;
use agent_hud_agents::brand::{Kind, Reason};

/// Why a message does not go where only the desktop app is chosen and a
/// Codex in a terminal holds the thread: Codex's queue would run it there.
pub(super) fn held_in_a_terminal() -> Failure {
    Failure::Unsupported(Reason::NotChosen.told(Some(Kind::Desktop)))
}
