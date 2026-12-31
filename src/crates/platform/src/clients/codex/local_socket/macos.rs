use super::{Instant, LocalSocket};

impl LocalSocket {
    /// The shared Codex app-server uses a separate deadline for each exchange.
    pub(crate) fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = deadline;
    }
}
