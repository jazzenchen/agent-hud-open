//! Which app has a file open, by name: asked of lsof, which every Mac has.
use super::process::{bsd_info, executable_path};
use std::{path::Path, process::Command};

/// The app of the process that has `path` open, other than this one, by
/// `holder_name`: ChatGPT for the Codex inside it, the terminal for a Codex
/// started in one. None where no process of this user has it open.
pub(crate) fn file_holder(path: &Path) -> Option<String> {
    app_name(file_holder_pid(path)?)
}

fn app_name(pid: i32) -> Option<String> {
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

/// One scan for the whole list, independent of the number of open threads.
pub(crate) fn codex_writer_lookup(folder: &Path) -> impl Fn(&str) -> Option<String> {
    let writers = codex_writers(folder);
    move |id| writers.get(id).cloned()
}

fn codex_writers(folder: &Path) -> std::collections::HashMap<String, String> {
    let mut writers = std::collections::HashMap::new();
    let Ok(output) = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-a", "-c", "codex", "-Fpn", "+d"])
        .arg(folder)
        .output()
    else {
        return writers;
    };
    let mut owner = None;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some(pid) = line.strip_prefix('p') {
            owner = pid.parse().ok().and_then(|pid| {
                if super::process::terminal_io(pid) {
                    Some("cli".to_owned())
                } else {
                    app_name(pid)
                }
            });
        } else if let (Some(name), Some(path)) = (&owner, line.strip_prefix('n')) {
            if let Some(id) = Path::new(path)
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_suffix(".lock"))
            {
                writers.insert(id.to_owned(), name.clone());
            }
        }
    }
    writers
}
