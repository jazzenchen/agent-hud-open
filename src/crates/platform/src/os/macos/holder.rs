//! Which app has a file open, by name: asked of lsof, which every Mac has.
use super::process::{bsd_info, executable_path};
use std::{path::Path, process::Command};

/// The app of the process that has `path` open, other than this one, by
/// `holder_name`: ChatGPT for the Codex inside it, the terminal for a Codex
/// started in one. None where no process of this user has it open.
pub(crate) fn file_holder(path: &Path) -> Option<String> {
    let pid = file_holder_pid(path)?;
    super::super::holder_name(pid as u32, true, |pid| {
        let pid = pid as i32;
        Some((bsd_info(pid)?.pbi_ppid, executable_path(pid)?))
    })
}

/// The process that has `path` open, other than this one.
pub(crate) fn file_holder_pid(path: &Path) -> Option<i32> {
    let output = Command::new("/usr/sbin/lsof")
        .args(["-t", "--"])
        .arg(path)
        .output()
        .ok()?;
    let own = std::process::id() as i32;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<i32>().ok())
        .find(|pid| *pid != own)
}
