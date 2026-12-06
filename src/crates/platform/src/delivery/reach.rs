//! What Agent HUD can do with one session beyond leaving it a message:
//! release Codex's queue, and whether an Antigravity session takes a
//! message at all or into its turn in progress.
use super::*;

impl LocalClients {
    /// Runs the next message Codex keeps queued for `thread`, whose last
    /// turn was stopped; false where nothing was started.
    pub fn codex_release_queue(&self, thread: &str) -> bool {
        valid_uuid(thread) && self.codex.release_queue(&self.paths.codex_data, thread)
    }
    /// Whether Antigravity session `session_id` takes no message at all: a
    /// conversation of its command line's that Agent HUD did not start. Its
    /// language server has none of those, and its agy server takes words
    /// only into what it started.
    pub fn antigravity_out_of_reach(&self, session_id: &str) -> bool {
        !self.to_server(Provider::Antigravity, session_id)
            && antigravity::of_command_line(session_id)
    }
    /// Whether a message goes into a turn in progress of Antigravity session
    /// `session_id`: a session of Agent HUD's own agy server takes a second
    /// prompt while a turn Agent HUD sent runs there; one of the apps' goes
    /// through the language server, while the person has its switch on.
    pub fn antigravity_takes_steer(&self, session_id: &str) -> bool {
        let provider = Provider::Antigravity;
        // Asked of the helper itself: Antigravity is driven over ACP for the
        // sessions it started, though its idle ones are not woken that way
        // (`acp_running` asks only of a client whose are).
        if self.to_server(provider, session_id) {
            return self
                .acp
                .as_ref()
                .is_some_and(|acp| acp.running(provider, session_id));
        }
        super::way::offered(self, provider, Operation::Steer) == Some(true)
    }
}
