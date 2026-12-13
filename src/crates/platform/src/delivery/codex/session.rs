//! Codex's driver: who holds a thread, by its writer lock, and taking it
//! over; archiving it is its app-server's (`archive`).
//!
//! Tried on 2026-12-12 (codex-cli 0.172, ChatGPT 26.1201): the program that
//! has a thread holds an `flock` on `thread-writer-locks/<thread>.lock` and
//! deletes the file when it exits cleanly; another `thread/resume` is
//! refused ("already has an active writer"). Once it let go, an app-server
//! of Agent HUD's resumes the thread with its whole history and runs a turn
//! with the model, thinking, approvals and sandbox it is given. The command
//! line shows a thread another program holds read-only ("press R"), and the
//! desktop app resumes it once it is free again.
use super::super::driver::{record, Along, Came, Cannot, Hold, Holder, Ours, SessionRef, WayIn};
use super::*;

/// The holder for a lock-holding program's name: the desktop app is named
/// for its bundle (ChatGPT) or Codex; anything else is a terminal's Codex.
fn holder(name: Option<&str>) -> Holder {
    match name {
        Some("ChatGPT" | "Codex") => Holder::CodexApp,
        _ => Holder::CodexCli,
    }
}

/// Codex's threads.
pub(in crate::delivery) struct SessionDriver {
    data: PathBuf,
    /// Where the takeovers are noted, beside the start receipts.
    receipts: PathBuf,
    transport: Arc<dyn CodexTransport>,
    timeout: Duration,
}

impl SessionDriver {
    pub fn new(
        data: PathBuf,
        receipts: PathBuf,
        transport: Arc<dyn CodexTransport>,
        timeout: Duration,
    ) -> Self {
        Self {
            data,
            receipts,
            transport,
            timeout,
        }
    }

    fn noted(&self, thread: &str) -> bool {
        record::noted(&self.receipts, Provider::Codex, thread)
    }

    /// The program that holds the thread's writer lock, by name where it is
    /// known. Agent HUD's own app-server goes by `os::OURS`.
    fn lock_holder(&self, thread: &str) -> Option<String> {
        let locks = self.data.join("thread-writer-locks");
        crate::os::file_holder(&locks.join(format!("{thread}.lock")))
    }

    fn pass(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let threads = sessions
            .iter()
            .map(|session| session.id.clone())
            .collect::<Vec<_>>();
        self.transport
            .archive(&self.data, &threads, archived, self.timeout)
    }
}

impl crate::delivery::driver::SessionDriver for SessionDriver {
    fn holder(&self, thread: &str) -> Option<Hold> {
        if !valid_uuid(thread) {
            return None;
        }
        let noted = self.noted(thread);
        let open = thread_open(&self.data, thread);
        let name = open.then(|| self.lock_holder(thread)).flatten();
        // Nothing has it, or Agent HUD's own app-server runs a turn of it.
        if !open || name.as_deref() == Some(crate::os::OURS) {
            return Some(match noted {
                true => Hold::Ours,
                false => Hold::Free,
            });
        }
        // The person opened it again in another program: it is theirs now.
        if noted {
            record::remove(&self.receipts, Provider::Codex, thread);
        }
        Some(Hold::held(holder(name.as_deref()), name))
    }
    fn ours(&self, thread: &str) -> Ours {
        match thread_open(&self.data, thread) {
            false if self.noted(thread) => Ours::Idle,
            // A message of Agent HUD's runs in it now.
            true if self.lock_holder(thread).as_deref() == Some(crate::os::OURS) => Ours::Busy,
            _ => Ours::No,
        }
    }
    fn way_in(&self) -> Option<WayIn> {
        Some(WayIn::CodexServer)
    }
    fn along(&self) -> Along {
        match self.transport.archives() {
            true => Along::Yes,
            false => Along::No(Cannot::NotInstalled),
        }
    }
    fn along_session(&self, session: &SessionRef) -> Along {
        match self.along() {
            Along::Yes if thread_open(&self.data, &session.id) => Along::WhenFree,
            along => along,
        }
    }
    fn archive(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, true)
    }
    fn restore(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, false)
    }
    /// Nothing to start: each message to a thread Agent HUD took over runs in
    /// its own `codex exec resume` (`CodexTransport::deliver_own`), never the
    /// queue, which would wake the desktop app to take the thread back. The
    /// note says Agent HUD has it, until another program opens it or the
    /// person hands it back.
    fn take(&self, session: &SessionRef) -> Result<Hold> {
        record::write(&self.receipts, Provider::Codex, &session.id)?;
        Ok(Hold::Ours)
    }
    fn release(&self, thread: &str) -> Result<()> {
        record::remove(&self.receipts, Provider::Codex, thread);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_app_and_a_terminal_are_told_apart() {
        assert_eq!(holder(Some("ChatGPT")), Holder::CodexApp);
        assert_eq!(holder(Some("Codex")), Holder::CodexApp);
        assert_eq!(holder(Some("iTerm")), Holder::CodexCli);
        assert_eq!(holder(None), Holder::CodexCli);
    }
}
