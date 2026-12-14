//! Which program has a file open, by name: read from /proc.
use std::path::Path;

/// The program that has `path` open, other than this one, by
/// `holder_name` (the terminal for a Codex started in one). Only processes whose
/// open files this user may read are looked at. None where none has it open.
pub(crate) fn file_holder(path: &Path) -> Option<String> {
    let holder = u32::try_from(file_holder_pid(path)?).ok()?;
    super::super::holder_name(holder, false, |pid| {
        Some((
            parent(pid)?,
            std::fs::read_link(format!("/proc/{pid}/exe")).ok()?,
        ))
    })
}

/// The process that has `path` open, other than this one.
pub(crate) fn file_holder_pid(path: &Path) -> Option<i32> {
    let target = std::fs::canonicalize(path).ok()?;
    let own = std::process::id();
    std::fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| *pid != own)
        .find(|pid| {
            std::fs::read_dir(format!("/proc/{pid}/fd")).is_ok_and(|fds| {
                fds.flatten()
                    .any(|fd| std::fs::read_link(fd.path()).is_ok_and(|open| open == target))
            })
        })
        .and_then(|pid| i32::try_from(pid).ok())
}

/// The parent in a process's `stat`: the field after its state, which
/// follows its name in brackets.
fn parent(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}
