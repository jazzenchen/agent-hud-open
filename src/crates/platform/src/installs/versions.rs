//! A program's version, as it prints it.
use crate::os;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{PoisonError, RwLock},
    time::{Duration, Instant, SystemTime},
};

type Stamp = (u64, Option<SystemTime>);
static VERSIONS: RwLock<BTreeMap<PathBuf, (Stamp, Option<String>)>> = RwLock::new(BTreeMap::new());

/// Forgets the versions read ([`super::refresh`]).
pub(super) fn forget() {
    VERSIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

/// How long a program has to print its version.
const VERSION_TIME: Duration = Duration::from_secs(4);

/// What `program --version` prints, kept while the file stays the same.
/// None when it does not answer in time or prints no version: that never
/// says the program is not installed.
///
/// Only an answer is kept, and only a program's own: a run that did not
/// start or did not end in time is asked again next time, and so is a
/// script (a wrapper, a `.cmd` shim), whose file says nothing of the
/// program it runs.
pub fn version(program: &Path) -> Option<String> {
    let metadata = std::fs::metadata(program).ok()?;
    let stamp = (metadata.len(), metadata.modified().ok());
    if let Some((kept, version)) = VERSIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(program)
    {
        if *kept == stamp {
            return version.clone();
        }
    }
    let printed = run_version(program)?;
    let version = version_in(&printed);
    if !super::programs::is_script(program) {
        VERSIONS
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(program.to_path_buf(), (stamp, version.clone()));
    }
    version
}

/// The numbers of a version, to compare versions by: `1.5.22` is
/// `[1, 5, 22]`, and what follows a `-` or `+` (a pre-release, a build) is
/// left out.
pub fn version_numbers(version: &str) -> Vec<u64> {
    let version = version.trim().trim_start_matches('v');
    let end = version.find(['-', '+']).unwrap_or(version.len());
    version[..end]
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect()
}

/// Whether `version` is older than `oldest`. False when either does not
/// read as numbers: what can't be compared is not called old.
pub fn older(version: &str, oldest: &str) -> bool {
    let (version, oldest) = (version_numbers(version), version_numbers(oldest));
    !version.is_empty() && !oldest.is_empty() && version < oldest
}

fn run_version(program: &Path) -> Option<String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut command = os::engine_command(program, &["--version"]).ok()?;
    os::configure_command(&mut command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = os::spawn(&mut command).ok()?;
    let deadline = Instant::now() + VERSION_TIME;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    // A version is a line: far less than a pipe holds, so reading after the
    // program ended never waits.
    let mut printed = Vec::new();
    child
        .stdout
        .take()?
        .take(4096)
        .read_to_end(&mut printed)
        .ok()?;
    Some(String::from_utf8_lossy(&printed).into_owned())
}

/// The version in what a program printed: the first word of its first line
/// that reads as one (`2.1.335 (Claude Code)`, `codex-cli 0.173.0`).
pub(super) fn version_in(printed: &str) -> Option<String> {
    let line = printed.lines().find(|line| !line.trim().is_empty())?;
    line.split_whitespace()
        .map(|word| word.trim_start_matches('v').trim_end_matches([',', ';']))
        .find(|word| {
            word.starts_with(|c: char| c.is_ascii_digit())
                && word.contains('.')
                && word.len() <= 64
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-+_".contains(c))
        })
        .map(str::to_owned)
}
