//! The channel's housekeeping: what is old goes, but for what still says
//! whether a message was taken.
use super::*;

impl ClaudeChannel {
    /// Removes check-ins older than a day, and words taken a minute ago or
    /// older than an hour. Words a sender claimed and has not handed over or
    /// given back yet stay for `CLAIM_LIFETIME`. Where nothing took words
    /// that expired, the words go and their file says so for
    /// `UNTAKEN_LIFETIME` (`take_back`).
    pub fn sweep(&self, now: SystemTime) {
        if let Ok(files) = fs::read_dir(self.directory().join("sessions")) {
            for entry in files.flatten() {
                let path = entry.path();
                if file_age(&path, now) > Duration::from_secs(86_400) {
                    let _ = fs::remove_file(path);
                }
            }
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
                        } else {
                            Duration::from_secs(60)
                        };
                        // Words nothing took go as they expire, and their
                        // file stays to say so. A steer left for a Codex
                        // turn's hooks stays a day: its turn may read it
                        // again after a compaction however long that turn
                        // runs (`crate::steers`).
                        let gone = if value.get("turn").is_some() {
                            age > STEER_KEPT
                        } else if Self::untaken(&value) {
                            age > UNTAKEN_LIFETIME
                        } else {
                            (taken && age > kept)
                                || (age > PROMPT_LIFETIME + SETTLE
                                    && !Self::expire_untaken(&path, &value, now))
                        };
                        if gone {
                            let _ = fs::remove_file(path);
                        }
                    }
                }
                let _ = fs::remove_dir(folder.path());
            }
        }
    }
}

/// How long a steer left for a Codex turn's hooks stays in the folder.
const STEER_KEPT: Duration = Duration::from_secs(86_400);
