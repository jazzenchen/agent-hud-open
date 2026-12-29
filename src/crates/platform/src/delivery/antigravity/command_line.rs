//! Conversations of Antigravity's command line, which its language server
//! does not have.
/// Why a message did not go to a conversation of the command line's: the
/// language server has the apps' conversations and none of `agy`'s, and
/// answers "trajectory not found" for one (Windows, 2026-12-06).
pub(super) const WHY: &str = "This Antigravity session belongs to its command line (agy), which takes a message only in a session Agent HUD started.";

/// Whether the conversation `id` is kept by the command line alone: in its
/// folder, and in neither app's.
pub(super) fn only_its(id: &str) -> bool {
    let Some(home) = super::gemini_home() else {
        return false;
    };
    only_in(&home, id)
}

pub(in crate::delivery) fn only_in(home: &std::path::Path, id: &str) -> bool {
    if !crate::delivery::valid_uuid(id) {
        return false;
    }
    let kept = |folder: &str| {
        let app = home.join(folder);
        app.join("brain").join(id).is_dir()
            || app.join("conversations").join(format!("{id}.db")).is_file()
    };
    kept(agent_hud_agents::antigravity::acp::CLI_FOLDER)
        && !kept("antigravity")
        && !kept("antigravity-ide")
}
