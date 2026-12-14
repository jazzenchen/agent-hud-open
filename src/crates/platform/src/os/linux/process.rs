//! Linux process inspection through /proc. Only processes of the current user
//! are read.
use super::super::ProcessAncestor;
use std::{
    collections::{HashMap, HashSet},
    os::unix::fs::MetadataExt,
    path::PathBuf,
};

/// The hook's parent processes, nearest first, up to 16 or the first one that
/// belongs to another user. Linux has no application bundles.
pub(crate) fn parent_processes() -> Vec<ProcessAncestor> {
    let mut pid = unsafe { libc::getppid() };
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    while pid > 1 && result.len() < 16 && seen.insert(pid) {
        let directory = PathBuf::from(format!("/proc/{pid}"));
        if std::fs::metadata(&directory).map(|m| m.uid()).ok() != Some(unsafe { libc::getuid() }) {
            break;
        }
        let Ok(executable) = std::fs::read_link(directory.join("exe")) else {
            break;
        };
        let Ok(bytes) = std::fs::read(directory.join("cmdline")) else {
            break;
        };
        if bytes.len() > 1024 * 1024 {
            break;
        }
        let arguments = bytes
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect();
        let Ok(status) = std::fs::read_to_string(directory.join("status")) else {
            break;
        };
        let Some(parent) = status.lines().find_map(|l| {
            l.strip_prefix("PPid:")
                .and_then(|p| p.trim().parse::<i32>().ok())
        }) else {
            break;
        };
        result.push(ProcessAncestor {
            pid: u32::try_from(pid).ok(),
            executable,
            arguments,
            bundle: None,
        });
        pid = parent;
    }
    result
}

/// Not implemented on Linux: reading another process's environment is not
/// done here, so a daemon-served Codex TUI has no terminal target.
pub(crate) fn codex_cli_on_port(
    _port: u16,
    _wanted_env: &[&str],
) -> Option<(Vec<String>, HashMap<String, String>)> {
    None
}

/// Whether a process runs on `pid`, for Claude Code's process registry:
/// signal 0 only. No start is read yet, so a reused pid passes for the
/// registered process; `/proc/<pid>/stat`'s start time (clock ticks after
/// boot) would tell them apart.
pub(crate) fn process_runs(pid: i32, started: Option<i64>) -> bool {
    super::super::unix::pid_runs(pid, started, |_| None)
}

/// No start is read here yet (see `process_runs`).
pub(crate) fn process_start(_pid: i32) -> Option<i64> {
    None
}

/// The process on `pid`, told from any other that had or gets its pid by
/// when it started, in clock ticks after which boot.
pub(crate) fn process_stamp(pid: u32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(format!("{pid}@{}@{}", started_ticks(&stat)?, boot.trim()))
}

/// The start in a process's `stat`: its 22nd field. The second, its name in
/// brackets, may hold spaces and brackets of its own.
fn started_ticks(stat: &str) -> Option<u64> {
    let after_name = stat.rsplit_once(')')?.1;
    after_name.split_whitespace().nth(19)?.parse().ok()
}

/// Whether the stdin and stdout of the process on `pid` are terminals: both
/// link to a pseudo-terminal or a console.
pub(crate) fn terminal_io(pid: i32) -> bool {
    [0, 1].into_iter().all(|fd| terminal_at(pid, fd).is_some())
}

/// The terminal the process on `pid` writes to.
pub(crate) fn terminal_of(pid: i32) -> Option<PathBuf> {
    terminal_at(pid, 1)
}

fn terminal_at(pid: i32, fd: i32) -> Option<PathBuf> {
    let target = std::fs::read_link(format!("/proc/{pid}/fd/{fd}")).ok()?;
    let terminal =
        target.starts_with("/dev/pts") || target.to_string_lossy().starts_with("/dev/tty");
    terminal.then_some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_keeps_its_stamp_whatever_its_name() {
        let own = std::process::id();
        let stamp = process_stamp(own).unwrap();
        assert_eq!(process_stamp(own), Some(stamp));
        assert_eq!(process_stamp(u32::MAX), None);
        let fields = (3..=30)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        for name in ["kimi", "a b", "a) b (c"] {
            let stat = format!("7 ({name}) {fields}");
            assert_eq!(started_ticks(&stat), Some(22), "{name}");
        }
        assert_eq!(started_ticks("7 (kimi) S"), None);
    }
}
