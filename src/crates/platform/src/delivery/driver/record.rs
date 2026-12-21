//! The note Agent HUD keeps of each session it took over and runs itself,
//! beside its start receipts: `takeover-<Client>-<session>.json`. The note
//! alone proves nothing: a session is Agent HUD's only while no other
//! program has it (`SessionDriver::holder`).
use super::super::starts::read_json;
use super::*;

/// What a takeover left: when it was.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(in crate::delivery) struct Note {
    #[serde(default)]
    pub at_ms: u64,
}

fn path(receipts: &Path, provider: Provider, session: &str) -> Option<PathBuf> {
    (valid_uuid(session) || valid_name(session))
        .then(|| receipts.join(format!("takeover-{provider:?}-{session}.json")))
}

pub(in crate::delivery) fn read(
    receipts: &Path,
    provider: Provider,
    session: &str,
) -> Option<Note> {
    let path = path(receipts, provider, session)?;
    serde_json::from_value(read_json(&path)).ok()
}

pub(in crate::delivery) fn write(receipts: &Path, provider: Provider, session: &str) -> Result<()> {
    let path = path(receipts, provider, session)
        .ok_or_else(|| Failure::InvalidInput("Session identity".into()))?;
    let note = Note {
        at_ms: millis(SystemTime::now()),
    };
    std::fs::create_dir_all(receipts)?;
    atomic_json(&path, &note)
}

/// True only for the caller that actually removed the note.
pub(in crate::delivery) fn remove(receipts: &Path, provider: Provider, session: &str) -> bool {
    path(receipts, provider, session).is_some_and(|path| std::fs::remove_file(path).is_ok())
}

/// Whether a takeover note of `session` is kept beside the start receipts
/// in `starts` (`<receipts>/starts`, where both apps keep them).
pub(in crate::delivery) fn noted(starts: &Path, provider: Provider, session: &str) -> bool {
    read(starts, provider, session).is_some()
}
