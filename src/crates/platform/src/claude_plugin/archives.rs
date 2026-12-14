//! Sessions of the Claude app that Agent HUD asks it to archive or restore,
//! through the plugin in a session open there: the request is left for that
//! session (`archives/<session asked>/<id>.json`), and the plugin calls the
//! app's own session tool and writes back what it said. Only a session the
//! app runs has that tool, and says so as it checks in (`archives`).
use super::{millis, valid_name, write_json, ClaudeChannel, Refusal};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// How long a session may take to pick one up: its plugin looks every second.
pub const ARCHIVE_LIFETIME: Duration = Duration::from_secs(5);

/// What the plugin wrote back for a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppAnswer {
    /// Nothing yet.
    Waiting,
    /// The plugin took it and the app has not answered.
    Taken,
    /// What the app said, and whether as a refusal.
    Said { refused: bool, text: String },
    /// The call itself failed, so the app may have done it or not.
    Failed(String),
}

impl ClaudeChannel {
    /// The sessions open in the Claude app now whose plugin can ask the app
    /// to archive a session, the one that checked in last first.
    pub fn archivers(&self, now: SystemTime) -> Vec<String> {
        let mut found = self
            .running(now)
            .into_iter()
            .filter(|session| self.archives(session))
            .collect::<Vec<_>>();
        found.sort_by_cached_key(|session| {
            (
                std::cmp::Reverse(self.last_check_in(session)),
                session.clone(),
            )
        });
        found
    }

    fn archive_file(&self, asked: &str, id: &str) -> PathBuf {
        self.directory()
            .join("archives")
            .join(asked)
            .join(format!("{id}.json"))
    }

    /// Asks the app, through the session `asked`, to archive its session
    /// `local` (the app's own id of it), or to restore it.
    pub fn ask_archive(
        &self,
        asked: &str,
        id: &str,
        local: &str,
        archived: bool,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        if ![asked, id, local].into_iter().all(valid_name) {
            return Err(Refusal::InvalidInput("identity".into()));
        }
        let at = millis(now);
        let expires = at.saturating_add(ARCHIVE_LIFETIME.as_millis() as u64);
        let request = json!({"session":local,"archived":archived,"at":at,"expiresAt":expires});
        write_json(&self.archive_file(asked, id), &request)
    }

    pub fn archive_answer(&self, asked: &str, id: &str) -> AppAnswer {
        let value = fs::read(self.archive_file(asked, id))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .unwrap_or_default();
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        if let Some(text) = text("said") {
            return AppAnswer::Said {
                refused: value["isError"] == true,
                text,
            };
        }
        match text("failed") {
            Some(why) => AppAnswer::Failed(why),
            None if value.get("takenAt").is_some() => AppAnswer::Taken,
            None => AppAnswer::Waiting,
        }
    }

    /// Takes the request `id` away, answered or not.
    pub fn drop_archive(&self, asked: &str, id: &str) {
        let file = self.archive_file(asked, id);
        let _ = fs::remove_file(&file);
        if let Some(folder) = file.parent() {
            let _ = fs::remove_dir(folder);
        }
    }
}
