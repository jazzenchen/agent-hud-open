//! Turns that a run of Agent HUD's left when it ended. A client's server
//! may go on with such a turn by itself when it is next started
//! (Antigravity's does, at its first session: `acp-own`), with nobody
//! watching. So each turn Agent HUD sends is noted on disk while it runs,
//! beside where its session was started; before anything else is asked of
//! the server in a later run, every turn still noted is stopped, and the
//! message it was for says so. With Antigravity's server, stopped this way
//! first, no model call left for the turn (`acp-left`, 1.5.22 and 1.5.24);
//! left to itself the server made one as it resumed it. The server resumes
//! by itself and is cancelled after, so that none leaves is not promised.
use super::{defined, name, AcpDriver};
use crate::acp::AcpError;
use crate::delivery::journal::{read_attempt, write_attempt};
use crate::delivery::{DeliveryState, Provider};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

/// What the message of a stopped turn says.
pub(crate) const STOPPED: &str = "Agent HUD stopped while this turn ran, so the turn was stopped. Send the message again if it is still wanted.";

/// How often a turn that cannot be stopped is tried before it is given up:
/// its session may be gone.
const TRIES: u64 = 3;

impl AcpDriver {
    fn turn_at(&self, provider: Provider, session: &str) -> Option<PathBuf> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let named = !session.is_empty() && session.len() <= 128 && session.chars().all(plain);
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let name = format!("turn-{}-{session}.json", provider.as_str());
        kept.as_ref().filter(|_| named).map(|kept| kept.join(name))
    }

    fn live(&self) -> std::sync::MutexGuard<'_, super::Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that a turn Agent HUD sent runs in the server's session
    /// `session`, opened in `folder`; `record` is its message's own, where
    /// it has one. One that is over already is not kept.
    pub(super) fn turn_began(
        &self,
        provider: Provider,
        session: &str,
        folder: &Path,
        record: Option<&Path>,
    ) {
        let Some(file) = self.turn_at(provider, session) else {
            return;
        };
        self.live().insert((provider, session.to_owned()));
        let note = json!({ "folder": folder, "record": record });
        let _ = crate::delivery::atomic_json(&file, &note);
        let client = defined(provider.as_str()).map(|(agent, _)| agent.id);
        if !client.is_some_and(|client| self.acp.running(client, session)) {
            self.turn_over(provider, session);
        }
    }

    /// The turn in the server's session `session` is over.
    pub(super) fn turn_over(&self, provider: Provider, session: &str) {
        self.live().remove(&(provider, session.to_owned()));
        if let Some(file) = self.turn_at(provider, session) {
            let _ = std::fs::remove_file(file);
        }
    }

    /// The turns noted for `provider` that this run did not send: each
    /// session's id, with its note's file.
    fn left(&self, provider: Provider) -> Vec<(String, PathBuf)> {
        let prefix = format!("turn-{}-", provider.as_str());
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let notes = kept.as_ref().and_then(|kept| std::fs::read_dir(kept).ok());
        let live = self.live();
        let mut left = Vec::new();
        for note in notes.into_iter().flatten().flatten() {
            let name = note.file_name();
            let session = name.to_str().and_then(|name| name.strip_prefix(&prefix));
            let session = session.and_then(|name| name.strip_suffix(".json"));
            if let Some(session) = session.filter(|s| !live.contains(&(provider, (*s).to_owned())))
            {
                left.push((session.to_owned(), note.path()));
            }
        }
        left
    }

    /// Stops every turn an earlier run left with `provider`, and has each
    /// one's message say so, before anything of this run goes to the
    /// server. Fails, with the reason, while one cannot be stopped: its
    /// note stays for the next try, and nothing is sent meanwhile, as the
    /// server would go on with the turn. After `TRIES` it is given up.
    pub(super) fn halt_left(&self, provider: Provider) -> Result<(), AcpError> {
        for (session, file) in self.left(provider) {
            let note = std::fs::read(&file).ok();
            let note: Value = note
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default();
            let record = note["record"].as_str().map(PathBuf::from);
            let halted = match (note["folder"].as_str(), self.command(provider)) {
                (Some(folder), Some(command)) => {
                    self.acp.halt(&command, &session, Path::new(folder))
                }
                (None, _) => Ok(()),
                (_, None) => Err(AcpError::Unsupported(format!(
                    "{} was not found",
                    name(provider)
                ))),
            };
            let tries = note["tries"].as_u64().unwrap_or(0) + 1;
            match halted {
                Err(error) if tries < TRIES => {
                    let mut note = note;
                    note["tries"] = json!(tries);
                    let _ = crate::delivery::atomic_json(&file, &note);
                    return Err(AcpError::Failed(format!(
                        "Agent HUD could not stop a turn its last run left in {} ({}), so nothing was sent: it will try again",
                        name(provider),
                        super::words(error)
                    )));
                }
                _ => {
                    mark(record.as_deref());
                    let _ = std::fs::remove_file(&file);
                }
            }
        }
        Ok(())
    }

    /// Asks the clients to stop every turn of this run that still runs,
    /// and has their messages say so: for when the app quits. Their notes
    /// stay, so that the next run makes sure of it.
    pub(super) fn stop_running(&self) {
        let live: Vec<_> = self.live().iter().cloned().collect();
        for (provider, session) in live {
            let Some((agent, _)) = defined(provider.as_str()) else {
                continue;
            };
            if !self.acp.cancel(agent.id, &session) {
                continue;
            }
            let note = self.turn_at(provider, &session);
            let note = note.and_then(|file| std::fs::read(file).ok());
            let note: Option<Value> = note.and_then(|bytes| serde_json::from_slice(&bytes).ok());
            let record = note.as_ref().and_then(|note| note["record"].as_str());
            mark(record.map(Path::new));
        }
    }
}

/// Has the message of `record` say that its turn was stopped, where it
/// still says that the turn began.
fn mark(record: Option<&Path>) {
    let Some(record) = record else {
        return;
    };
    if let Ok(Some(mut attempt)) = read_attempt(record) {
        if attempt.receipt.state == DeliveryState::Started {
            attempt.receipt.state = DeliveryState::Interrupted;
            attempt.receipt.reason = Some(STOPPED.into());
            attempt.settled = true;
            let _ = write_attempt(record, &attempt, false);
        }
    }
}
