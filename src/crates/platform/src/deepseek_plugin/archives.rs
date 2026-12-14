//! Sessions a Harness host is asked to archive or restore, and what its
//! plugin wrote back (`agent-hud-archive.mjs`).
use super::{DeepSeekChannel, Host};
use crate::claude_plugin::{millis, valid_name, write_json, Refusal};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// The plugin's channel version that archives.
const ARCHIVE_VERSION: u64 = 7;
/// How long a host may take to pick one up: its plugin looks every second.
pub(crate) const ARCHIVE_LIFETIME: Duration = Duration::from_secs(5);

/// What came of one, as the plugin wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Archived {
    Done,
    /// The session has work running, which Harness does not stop for this.
    Active,
    Refused,
}

impl DeepSeekChannel {
    /// The host to ask about `session`: the one that has it open, else the
    /// Desktop app's; none where no host runs a plugin that archives.
    pub(crate) fn archiving_host(&self, session: &str, now: SystemTime) -> Option<u32> {
        let hosts = self.hosts(now);
        let takes = |host: &&Host| host.version >= ARCHIVE_VERSION;
        let open = self.host(session, now);
        hosts
            .iter()
            .filter(takes)
            .find(|host| Some(host.process) == open)
            .or_else(|| hosts.iter().find(takes))
            .map(|host| host.process)
    }

    fn archive_file(&self, host: u32, id: &str) -> PathBuf {
        self.directory
            .join("archives")
            .join(host.to_string())
            .join(format!("{id}.json"))
    }

    /// Asks `host` to archive `session`, or to restore it.
    pub(crate) fn ask_archive(
        &self,
        host: u32,
        id: &str,
        session: &str,
        archived: bool,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        if !valid_name(id) || !valid_name(session) {
            return Err(Refusal::InvalidInput("identity".into()));
        }
        let at = millis(now);
        let expires = at.saturating_add(ARCHIVE_LIFETIME.as_millis() as u64);
        let request = json!({"sessionId":session,"archived":archived,"at":at,"expiresAt":expires});
        write_json(&self.archive_file(host, id), &request)
    }

    /// What came of the request `id`; None while nothing has.
    pub(crate) fn archive_outcome(&self, host: u32, id: &str) -> Option<Archived> {
        let data = fs::read(self.archive_file(host, id)).ok()?;
        let value: Value = serde_json::from_slice(&data).ok()?;
        if value.get("doneAt").is_some() {
            return Some(Archived::Done);
        }
        value.get("refused")?;
        Some(match value["active"] == true {
            true => Archived::Active,
            false => Archived::Refused,
        })
    }

    /// Takes the request `id` away, answered or not.
    pub(crate) fn drop_archive(&self, host: u32, id: &str) {
        let file = self.archive_file(host, id);
        let _ = fs::remove_file(&file);
        if let Some(folder) = file.parent() {
            let _ = fs::remove_dir(folder);
        }
    }
}
