//! Codex: who holds a thread, by its writer lock, and taking it over.
//!
//! Tried on 2026-12-12 (codex-cli 0.172, ChatGPT 26.1201): the program that
//! has a thread holds an `flock` on `thread-writer-locks/<thread>.lock` and
//! deletes the file when it exits cleanly; another `thread/resume` is
//! refused ("already has an active writer"). Once it let go, an app-server
//! of Agent HUD's resumes the thread with its whole history and runs a turn
//! with the model, thinking, approvals and sandbox it is given. The command
//! line shows a thread another program holds read-only ("press R"), and the
//! desktop app resumes it once it is free again.
use super::*;
use crate::delivery::codex;

/// The holder for a lock-holding program's name: the desktop app is named
/// for its bundle (ChatGPT) or Codex; anything else is a terminal's Codex.
fn holder(name: Option<&str>) -> Holder {
    match name {
        Some("ChatGPT" | "Codex") => Holder::CodexApp,
        _ => Holder::CodexCli,
    }
}

pub(super) fn hold(starts: &SessionStarts, session: &str) -> Option<Hold> {
    if !valid_uuid(session) {
        return None;
    }
    let data = &starts.config.codex_data;
    let note = record::read(&starts.receipts, Provider::Codex, session);
    if !codex::thread_open(data, session) {
        return Some(match note {
            Some(_) => Hold::Ours { job: None },
            None => Hold::Free,
        });
    }
    let lock = data
        .join("thread-writer-locks")
        .join(format!("{session}.lock"));
    let name = crate::os::file_holder(&lock);
    if name.as_deref() == Some(crate::os::OURS) {
        // Agent HUD's own app-server runs a turn of it now.
        return Some(match note {
            Some(_) => Hold::Ours { job: None },
            None => Hold::Free,
        });
    }
    // The person opened it again in another program: it is theirs now.
    if note.is_some() {
        record::remove(&starts.receipts, Provider::Codex, session);
    }
    Some(Hold::Held {
        holder: holder(name.as_deref()),
        name,
    })
}

/// Nothing to start: each message to a thread Agent HUD took over runs in
/// its own `codex exec resume` (`CodexTransport::deliver_own`), never the
/// queue, which would wake the desktop app to take the thread back. The
/// note says Agent HUD has it, until another program opens it or the
/// person hands it back.
pub(super) fn take(starts: &SessionStarts, session: &str) -> Result<()> {
    record::write(&starts.receipts, Provider::Codex, session, None)
}

pub(super) fn hand_back(starts: &SessionStarts, session: &str) -> Result<()> {
    record::remove(&starts.receipts, Provider::Codex, session);
    Ok(())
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
