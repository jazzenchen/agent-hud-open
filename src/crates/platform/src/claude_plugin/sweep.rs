//! The channel's housekeeping: what is old goes, but for what still says
//! whether a message was taken.
use super::*;

impl ClaudeChannel {
    /// Removes check-ins and command lists older than a day, and words taken a minute ago or
    /// older than an hour; words a client's own queue still holds stay for
    /// `QUEUED_LIFETIME`, so what becomes of them is still read. Words a
    /// sender claimed and has not handed over or given back yet stay for
    /// `CLAIM_LIFETIME`. Where nothing took words
    /// that expired, the words go and their file says so for
    /// `UNTAKEN_LIFETIME` (`take_back`).
    pub fn sweep(&self, now: SystemTime) {
        // A session's list of commands goes with its check-in.
        for folder in ["sessions", "commands"] {
            let Ok(files) = fs::read_dir(self.directory().join(folder)) else {
                continue;
            };
            for entry in files.flatten() {
                let path = entry.path();
                if file_age(&path, now) > Duration::from_secs(86_400) {
                    let _ = fs::remove_file(path);
                }
            }
        }
        // Requests nobody came back for: the app was closed meanwhile.
        for folder in subfolders(&self.directory().join("archives")) {
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if file_age(&path, now) > Duration::from_secs(3_600) {
                    let _ = fs::remove_file(path);
                }
            }
            let _ = fs::remove_dir(folder);
        }
        if let Ok(folders) = fs::read_dir(self.directory().join("prompts")) {
            for folder in folders.flatten() {
                if let Ok(files) = fs::read_dir(folder.path()) {
                    for entry in files.flatten() {
                        let path = entry.path();
                        // What a claim or a withdrawal says of its message
                        // stays as long as that does, whichever is met first:
                        // without its claim, words a hook took would read as
                        // words nothing took.
                        let message = path.with_extension("json");
                        if path != message && message.exists() {
                            continue;
                        }
                        let age = file_age(&path, now);
                        let value = fs::read(&path)
                            .ok()
                            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                            .unwrap_or_default();
                        let taken = value.get("takenAt").is_some();
                        let claimed = value["claimed"] == true && value.get("startedAt").is_none();
                        let kept = if claimed {
                            CLAIM_LIFETIME
                        } else if queued(&value) {
                            QUEUED_LIFETIME
                        } else {
                            Duration::from_secs(60)
                        };
                        // Words nothing took go as they expire, and their
                        // file stays to say so.
                        let gone = if Self::untaken(&value) {
                            age > UNTAKEN_LIFETIME
                        } else if taken {
                            age > kept
                        } else {
                            age > PROMPT_LIFETIME + SETTLE
                                && !Self::expire_untaken(&path, &value, now)
                        };
                        if gone {
                            let _ = fs::remove_file(path);
                        }
                    }
                }
                // A sender creates the folder before checking its owner and
                // publishing the first prompt. Do not race that first write.
                if file_age(&folder.path(), now) > PROMPT_LIFETIME {
                    let _ = fs::remove_dir(folder.path());
                }
            }
        }
    }
}

fn subfolders(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

/// How long words a client's own queue holds stay, while nothing says they
/// left it: their file is written again when they do.
pub const QUEUED_LIFETIME: Duration = Duration::from_secs(86_400);

/// Whether the file says its words wait in the client's own queue
/// (`queuedAt`): behind a turn in Harness's, which its plugin can still take
/// them out of (Open #145), or, for a steer, in Claude Code's, which takes
/// them in after the tool calls under way and gives them back to nobody.
pub(crate) fn queued(prompt: &Value) -> bool {
    prompt.get("queuedAt").is_some()
        && ["startedAt", "cancelledAt", "refused", "expiredAt"]
            .iter()
            .all(|key| prompt.get(*key).is_none())
}
