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
use super::super::driver::{
    record, Along, Came, Cannot, Hold, Holder, Ours, Seize, SessionRef, WayIn, HELD,
};
use super::*;

/// The holder for a lock-holding program's name: the desktop app is named
/// for its bundle (ChatGPT) or Codex; anything else is a terminal's Codex.
pub(in crate::delivery) fn desktop_holder(name: &str) -> bool {
    matches!(name, "ChatGPT" | "Codex")
}

fn holder(name: Option<&str>) -> Holder {
    match name {
        Some(name) if desktop_holder(name) => Holder::CodexApp,
        _ => Holder::CodexCli,
    }
}

// A terminal may connect to the same app-server daemon as the desktop.
// The command has to resume this exact thread, not just mention its id.
fn resumes(command: &str, thread: &str) -> bool {
    let mut args = command.split_whitespace().rev();
    let mut arg = || args.next().map(|word| word.trim_matches('"'));
    arg() == Some(thread)
        && arg() == Some("resume")
        && match arg() {
            Some(super::RESUME_CONFIG) if arg() == Some("-c") => arg(),
            exe => exe,
        }
        .is_some_and(|exe| {
            let name = exe.rsplit(['/', '\\']).next().unwrap_or_default();
            name.eq_ignore_ascii_case("codex") || name.eq_ignore_ascii_case("codex.exe")
        })
}

pub(in crate::delivery) fn cli_resumes(processes: &[crate::os::ProcessInfo], thread: &str) -> bool {
    processes.iter().any(|p| {
        let name = p.executable.rsplit(['/', '\\']).next().unwrap_or_default();
        (name.eq_ignore_ascii_case("codex") || name.eq_ignore_ascii_case("codex.exe"))
            && resumes(&p.command, thread)
    })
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

    /// The process that has the thread's writer lock, where it is Codex in a
    /// terminal, which runs that thread alone. The desktop app's server, the
    /// shared one and an editor's run every thread they have open and are on
    /// no terminal.
    fn terminal(&self, thread: &str) -> Option<i32> {
        let locks = self.data.join("thread-writer-locks");
        crate::os::file_holder_pid(&locks.join(format!("{thread}.lock")))
            .filter(|pid| crate::os::terminal_io(*pid))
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
        if noted && (running(&self.data, thread) || shared::loaded(&self.data, thread)) {
            return Some(Hold::Ours);
        }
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
        if holder(name.as_deref()) == Holder::CodexApp
            && crate::os::codex_processes().is_ok_and(|ps| cli_resumes(&ps, thread))
        {
            return Some(Hold::held(Holder::CodexCli, None));
        }
        Some(Hold::held(holder(name.as_deref()), name))
    }
    fn ours(&self, thread: &str) -> Ours {
        if running(&self.data, thread) {
            return Ours::Busy;
        }
        if self.noted(thread) && shared::loaded(&self.data, thread) {
            return Ours::Idle;
        }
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
    /// Not where the person chose the desktop app alone for Codex: a thread
    /// taken over runs in the command line.
    fn may_seize(&self, thread: &str) -> Seize {
        use agent_hud_agents::brand::Kind;
        let runs = self.transport.archives() && super::super::codex_pinned() != Some(Kind::Desktop);
        if !valid_uuid(thread) || !runs {
            return Seize::No;
        }
        if !thread_open(&self.data, thread) {
            return match self.noted(thread) {
                true => Seize::No,
                false => Seize::Now,
            };
        }
        if !crate::os::ENDS_PROCESSES || self.terminal(thread).is_none() {
            return Seize::No;
        }
        match threads::between_turns(&self.data, thread) {
            true => Seize::Now,
            false => Seize::AfterTurn,
        }
    }
    /// Tried on 2026-12-14 (codex-cli 0.177.4): Codex ends on any signal at
    /// once and lets go of the lock, but leaves its terminal as it had set it
    /// up, so that is undone for it.
    fn end_holder(&self, thread: &str) -> Result<()> {
        if !thread_open(&self.data, thread) {
            return Ok(());
        }
        let pid = self
            .terminal(thread)
            .filter(|_| self.may_seize(thread) == Seize::Now)
            .ok_or_else(|| Failure::Rejected(format!("{HELD}: a turn runs")))?;
        let terminal = crate::os::terminal_of(pid);
        crate::os::end_process(pid)?;
        let began = std::time::Instant::now();
        while thread_open(&self.data, thread) {
            if began.elapsed() > Duration::from_secs(10) {
                return Err(Failure::TimedOut);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Some(terminal) = terminal {
            crate::os::settle_terminal(&terminal, &format!("codex resume {thread}"));
        }
        Ok(())
    }
    /// Nothing to start: each message to a thread Agent HUD took over runs in
    /// its own `codex exec resume` (`CodexTransport::deliver_own`), never the
    /// queue, which would wake the desktop app to take the thread back. The
    /// note says Agent HUD has it, until another program opens it or the
    /// person hands it back.
    fn take(&self, session: &SessionRef) -> Result<Hold> {
        record::taken(&self.receipts, Provider::Codex, session)?;
        Ok(Hold::Ours)
    }
    fn release(&self, thread: &str) -> Result<bool> {
        Ok(record::remove(&self.receipts, Provider::Codex, thread))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resume_identifies_the_exact_cli_session_only() {
        assert!(super::resumes("/usr/bin/codex resume abc", "abc"));
        assert!(super::resumes(
            r#""C:\Program Files\codex.exe" resume "abc""#,
            "abc"
        ));
        assert!(super::resumes(
            "codex -c check_for_update_on_startup=false resume abc",
            "abc"
        ));
        for other in [
            "codex resume abcd",
            "codex exec resume abc",
            "codex app-server abc",
            "echo resume abc",
        ] {
            assert!(!super::resumes(other, "abc"));
        }
    }
    use super::*;

    #[test]
    fn the_desktop_app_and_a_terminal_are_told_apart() {
        assert_eq!(holder(Some("ChatGPT")), Holder::CodexApp);
        assert_eq!(holder(Some("Codex")), Holder::CodexApp);
        assert_eq!(holder(Some("iTerm")), Holder::CodexCli);
        assert_eq!(holder(None), Holder::CodexCli);
    }
}
