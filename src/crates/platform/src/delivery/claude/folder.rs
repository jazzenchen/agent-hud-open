//! Where Claude Code's background job of a session starts, and whether Claude
//! Code starts one there at all.
//!
//! Seen on 2026-12-17 (2.1.346): a conversation's `cwd` follows every `cd` the
//! agent ran, while its latest `relocated` line names the folder the session
//! itself belongs to: the one it began in, or the worktree it moved into. The
//! Claude app runs the session there too. `claude --bg` starts only where
//! Claude Code trusts the project: the nearest folder with `.git` in it (or
//! the folder itself, with none above), as `.claude.json` records it. A
//! trusted folder above a repository of its own does not count, and the home
//! folder never does.
use super::super::files::end_of;
use super::super::starts::StartConfig;
use super::*;
use serde_json::Value;
use std::{fs, path::Path};

/// How much of the end of a conversation file is read for where it is now.
const TAIL: u64 = 1024 * 1024;
/// The most of Claude Code's global configuration that is read.
const GLOBAL_MOST: usize = 32 * 1024 * 1024;

/// Session `session`'s conversation file. Claude Code keeps it under
/// `projects` in a folder named after the session's with the separators
/// lost, so the name alone does not give the folder back.
fn conversation(claude_config: &Path, session: &str) -> Option<PathBuf> {
    fs::read_dir(claude_config.join("projects"))
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(format!("{session}.jsonl")))
        .find(|file| file.is_file())
}

/// From the end of the conversation file back, the first line `pick` finds
/// something in; `marks` is in every line it may find something in.
fn latest(
    claude_config: &Path,
    session: &str,
    marks: &str,
    pick: impl Fn(&Value) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let end = end_of(&conversation(claude_config, session)?, TAIL)?;
    end.lines()
        .rev()
        .filter(|line| line.contains(marks))
        .find_map(|line| pick(&serde_json::from_str::<Value>(line).ok()?))
}

/// The folder the session belongs to now, by Claude Code's latest
/// `relocated` line.
fn belongs_in(claude_config: &Path, session: &str) -> Option<PathBuf> {
    latest(claude_config, session, "\"relocated\"", |line| {
        let relocated = line["type"] == "relocated";
        relocated.then(|| line["relocatedCwd"].as_str().map(PathBuf::from))?
    })
}

/// The folder the session's agent worked in last, wherever a `cd` took it.
fn worked_in(claude_config: &Path, session: &str) -> Option<PathBuf> {
    latest(claude_config, session, "\"cwd\"", |line| {
        line["cwd"].as_str().map(PathBuf::from)
    })
}

/// The folder session `session`'s conversation was started in: the first one
/// its conversation file names.
fn started_in(claude_config: &Path, session: &str) -> Option<PathBuf> {
    use std::io::BufRead;
    let file = conversation(claude_config, session)?;
    // Its first lines say how it was opened; a folder follows within a few.
    std::io::BufReader::new(fs::File::open(file).ok()?)
        .lines()
        .take(64)
        .map_while(|line| line.ok())
        .find_map(|line| {
            let line = serde_json::from_str::<Value>(&line).ok()?;
            line["cwd"].as_str().map(PathBuf::from)
        })
}

/// The folder a job of `session` starts in, the first of these that is there:
/// the one the session belongs to, the one it began in, `named` (where Agent
/// HUD saw it last), the one its agent worked in last. No process starts in a
/// folder that is gone, and a session outlives the worktree it worked in.
pub(super) fn job_folder(
    claude_config: &Path,
    session: &str,
    named: Option<&Path>,
) -> Result<PathBuf> {
    let named = || named.map(Path::to_path_buf);
    let ways: [&dyn Fn() -> Option<PathBuf>; 4] = [
        &|| belongs_in(claude_config, session),
        &|| started_in(claude_config, session),
        &named,
        &|| worked_in(claude_config, session),
    ];
    if let Some(folder) = ways.iter().filter_map(|way| way()).find(|f| f.is_dir()) {
        return Ok(folder);
    }
    let last = named().or_else(|| worked_in(claude_config, session));
    Err(Failure::Unavailable(format!(
        "The session's folder is gone: {}",
        last.unwrap_or_default().display()
    )))
}

/// Whether Claude Code starts a background job in `folder`, by what its
/// global configuration says of the project there. Unsure means no.
pub(super) fn trusted(config: &StartConfig, folder: &Path) -> bool {
    let project = folder
        .ancestors()
        .find(|above| above.join(".git").exists())
        .unwrap_or(folder);
    if project == config.home {
        return false;
    }
    // Beside `CLAUDE_CONFIG_DIR` when that is set, else in the home folder.
    let global = match config.claude_config == config.home.join(".claude") {
        true => config.home.join(".claude.json"),
        false => config.claude_config.join(".claude.json"),
    };
    let read = fs::read(global)
        .ok()
        .filter(|bytes| bytes.len() < GLOBAL_MOST);
    let Some(global) = read.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) else {
        return false;
    };
    // Independent tasks are direct UUID children of the exact Claude
    // directory trusted at start. Do not inherit trust for arbitrary
    // projects, nested repositories or links out of the task directory.
    let tasks = config.task_root.join("claude");
    let project = if project == folder
        && folder.parent() == Some(tasks.as_path())
        && folder
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(valid_uuid)
        && matches!(folder.join(".git").try_exists(), Ok(false))
        && folder
            .canonicalize()
            .ok()
            .zip(tasks.canonicalize().ok())
            .is_some_and(|(child, parent)| {
                child.parent() == Some(parent.as_path()) && child.file_name() == folder.file_name()
            }) {
        tasks.as_path()
    } else {
        project
    };
    // Claude Code writes Windows paths with forward slashes.
    let key = |path: &Path| path.to_string_lossy().replace('\\', "/");
    global["projects"].as_object().is_some_and(|projects| {
        projects.iter().any(|(path, project_config)| {
            key(Path::new(path)) == key(project) && project_config["hasTrustDialogAccepted"] == true
        })
    })
}

#[cfg(test)]
mod tests;
