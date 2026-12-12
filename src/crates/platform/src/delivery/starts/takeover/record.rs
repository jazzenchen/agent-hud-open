//! The note Agent HUD keeps of each session it took over, beside its start
//! receipts: `takeover-<Client>-<session>.json`, with the Claude Code job
//! that runs it. The note alone proves nothing: a session is Agent HUD's
//! only while the note's job, or no other program, has it (`super::hold`).
use super::*;

/// What a takeover left: the Claude Code job, where there is one, and when.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Note {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    #[serde(default)]
    pub at_ms: u64,
}

fn path(receipts: &Path, provider: Provider, session: &str) -> Option<PathBuf> {
    (valid_uuid(session) || valid_name(session))
        .then(|| receipts.join(format!("takeover-{provider:?}-{session}.json")))
}

pub(super) fn read(receipts: &Path, provider: Provider, session: &str) -> Option<Note> {
    let path = path(receipts, provider, session)?;
    serde_json::from_value(read_json(&path)).ok()
}

pub(super) fn write(
    receipts: &Path,
    provider: Provider,
    session: &str,
    job: Option<&str>,
) -> Result<()> {
    let path = path(receipts, provider, session)
        .ok_or_else(|| Failure::InvalidInput("Session identity".into()))?;
    let note = Note {
        job: job.map(str::to_owned),
        at_ms: millis(SystemTime::now()),
    };
    fs::create_dir_all(receipts)?;
    atomic_json(&path, &note)
}

pub(super) fn remove(receipts: &Path, provider: Provider, session: &str) {
    if let Some(path) = path(receipts, provider, session) {
        let _ = fs::remove_file(path);
    }
}

/// Whether a takeover note of `session` is kept beside the start receipts
/// in `starts` (`<receipts>/starts`, where both apps keep them).
pub(in crate::delivery) fn noted(starts: &Path, provider: Provider, session: &str) -> bool {
    read(starts, provider, session).is_some()
}
