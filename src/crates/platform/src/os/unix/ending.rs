//! Ending a client's process that has a session alone, and leaving the
//! terminal it ran in usable (`delivery::seize`).
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::Path};

pub(crate) const ENDS_PROCESSES: bool = true;

/// Asks the process on `pid` to end; one that is gone already has.
pub(crate) fn end_process(pid: i32) -> std::io::Result<()> {
    if pid <= 1 {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: kill takes no memory of ours; `pid` names one process.
    if unsafe { libc::kill(pid, libc::SIGTERM) } == 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::ESRCH) => Ok(()),
        _ => Err(error),
    }
}

/// What Codex's window sets on its terminal, taken back: the screen of its
/// own, the mouse, focus and paste reports, its keyboard modes and a hidden
/// cursor.
const PLAIN: &str = "\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l\x1b[?1004l\x1b[?2004l\x1b[<u\x1b[>4;0m\x1b[?1049l\x1b[?25h\x1b[0m";

/// Undoes that on `terminal`, whose program is gone, and says there which
/// `command` opens the session again. Best effort: the shell there sets its
/// own line editing up again.
pub(crate) fn settle_terminal(terminal: &Path, command: &str) {
    let opened = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK)
        .open(terminal);
    if let Ok(mut terminal) = opened {
        let _ = write!(terminal, "{PLAIN}\r\nAgent HUD: {command}\r\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_is_ended_once_and_never_a_whole_group() {
        use std::os::unix::process::ExitStatusExt;
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        end_process(pid).unwrap();
        assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGTERM));
        end_process(pid).unwrap();
        for group in [-1, 0, 1] {
            assert!(end_process(group).is_err());
        }
    }
}
