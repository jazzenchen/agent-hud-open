//! The commit a folder's git repository is at, and whether its tracked files
//! have changes not committed yet: what an agent message says of its sender's
//! code, so the recipient can tell which version a conclusion is about
//! (agent-hud-open #105).
//!
//! Read with one `git status` that takes no lock and writes nothing, only in
//! a folder inside a work tree, and given up on after `wait`.
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// A repository's commit, as its first 8 hex digits, and whether tracked
/// files differ from it (staged or not; untracked files do not count).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commit {
    pub head: String,
    pub dirty: bool,
}

/// The commit `folder`'s repository is at, or None: not in a work tree, no
/// git that runs here, no commit yet, or no answer within `wait`.
pub fn commit(folder: &Path, wait: Duration) -> Option<Commit> {
    if !folder.ancestors().any(|dir| dir.join(".git").exists()) {
        return None;
    }
    let mut command = Command::new(crate::os::git_command()?);
    command
        .args([
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=no",
            "--ignore-submodules=dirty",
        ])
        .current_dir(folder)
        // Read only: never wait for, take or refresh the index lock.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::os::configure_command(&mut command);
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    // Read as it comes, so a long list of changes never fills the pipe.
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        out
    });
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if began.elapsed() >= wait => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    parse(&String::from_utf8_lossy(&reader.join().ok()?))
}

/// `git status --porcelain=v2 --branch`: the `# branch.oid` header names the
/// commit (`(initial)` before the first), and any line that is not a header
/// is a changed file.
fn parse(status: &str) -> Option<Commit> {
    let mut head = None;
    let mut dirty = false;
    for line in status.lines() {
        if let Some(oid) = line.strip_prefix("# branch.oid ") {
            head = oid
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
                .then(|| oid.chars().take(8).collect::<String>())
                .filter(|head| head.len() == 8);
        } else if !line.is_empty() && !line.starts_with('#') {
            dirty = true;
        }
    }
    Some(Commit { head: head?, dirty })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_names_the_commit_and_any_other_line_a_change() {
        let clean = "# branch.oid 882cfc85a1b2c3d4e5f6\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +0 -0\n";
        assert_eq!(
            parse(clean),
            Some(Commit {
                head: "882cfc85".into(),
                dirty: false
            })
        );
        let changed = format!("{clean}1 .M N... 100644 100644 100644 aaa bbb src/lib.rs\n");
        assert_eq!(parse(&changed).map(|commit| commit.dirty), Some(true));
        // Before the first commit there is none to name.
        assert_eq!(parse("# branch.oid (initial)\n# branch.head main\n"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn a_folder_outside_any_work_tree_names_no_commit() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(commit(temp.path(), Duration::from_secs(1)), None);
    }

    #[test]
    fn a_repository_names_its_commit_and_then_its_changes() {
        let Some(git) = crate::os::git_command() else {
            return; // No git that runs here.
        };
        let temp = tempfile::tempdir().unwrap();
        let repo = temp.path().join("repo");
        // Owned by this user, as git wants a repository it reads to be.
        crate::os::private_directory(&repo).unwrap();
        let run = |args: &[&str]| {
            let status = Command::new(&git)
                .args(args)
                .current_dir(&repo)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@example.com")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@example.com")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?}");
        };
        run(&["init", "-q"]);
        // No commit yet: nothing to name.
        assert_eq!(commit(&repo, Duration::from_secs(5)), None);
        std::fs::write(repo.join("a.txt"), "one").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "first"]);
        let first = commit(&repo, Duration::from_secs(5)).unwrap();
        assert_eq!(first.head.len(), 8);
        assert!(!first.dirty);
        // An untracked file is no change; an edit to a tracked one is.
        std::fs::write(repo.join("b.txt"), "new").unwrap();
        assert!(!commit(&repo, Duration::from_secs(5)).unwrap().dirty);
        std::fs::write(repo.join("a.txt"), "two").unwrap();
        let edited = commit(&repo.join("."), Duration::from_secs(5)).unwrap();
        assert_eq!(edited.head, first.head);
        assert!(edited.dirty);
    }
}
