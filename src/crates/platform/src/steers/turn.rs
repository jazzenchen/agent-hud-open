//! The turn a session's steer hooks run in (`turns/<key>.json`), changed
//! only under its lock.
use super::read;
use crate::delivery::atomic_json;
use crate::hooks::rewake::Process;
use serde::{Deserialize, Serialize};
use std::{fs, time::Duration};

/// How long after a turn's end a hook counts as one it left behind, where
/// the host does not say when a process started.
const LATE: Duration = Duration::from_secs(5);

/// The turn a session's steer hooks run in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Turn {
    pub id: String,
    /// The client process that runs the hooks.
    pub client: Process,
    /// When it ended, in Unix milliseconds.
    #[serde(default)]
    pub ended: Option<i64>,
    /// The user stopped it: no hook of it reopens it.
    #[serde(default)]
    pub interrupted: bool,
}

impl Turn {
    /// Whether `hook`, which runs at `now`, was started before the turn
    /// ended: the client starts a tool call's hook beside the turn, which can
    /// be over before that hook gets to run.
    pub(super) fn left_behind(&self, hook: Process, now: i64) -> bool {
        self.ended.is_some_and(|ended| match hook.started {
            Some(started) => started <= ended / 1000,
            None => now - ended < LATE.as_millis() as i64,
        })
    }
}

/// Whether the turn `turn` began before the turn `than`. Codex names a turn
/// with a version 7 UUID, which begins with the time it was made, so the
/// earlier one sorts first; ids of another form are never taken as earlier.
fn earlier(turn: &str, than: &str) -> bool {
    turn.len() == than.len() && turn < than
}

impl super::Steers {
    /// `hook` runs in `turn`, at `now`. False when the turn is over for it:
    /// it was stopped, it ended before this hook got to run, or a later turn
    /// began. A turn that ended and goes on (another stop hook carried it
    /// on) begins again.
    pub(crate) fn begin(
        &self,
        session: &str,
        turn: &str,
        (client, hook): (Process, Process),
        now: i64,
    ) -> bool {
        let begun = Turn {
            id: turn.into(),
            client,
            ended: None,
            interrupted: false,
        };
        self.update_turn(session, |known| match known {
            Some(known) if known.id == turn => {
                if known.interrupted || known.left_behind(hook, now) {
                    (None, false)
                } else if known.ended.is_none() && known.client == client {
                    (None, true)
                } else {
                    (Some(begun), true)
                }
            }
            // A hook of an earlier turn that runs late never takes the place
            // of the one in progress.
            Some(known) if earlier(turn, &known.id) => (None, false),
            _ => (Some(begun), true),
        })
        .unwrap_or(false)
    }

    /// `turn` is over, if it is the one the record names.
    pub(crate) fn end(&self, session: &str, turn: &str, interrupted: bool, now: i64) {
        self.update_turn(session, |known| match known {
            Some(mut known) if known.id == turn => {
                known.ended = Some(now);
                known.interrupted |= interrupted;
                (Some(known), ())
            }
            _ => (None, ()),
        });
    }

    /// Reads the session's turn record and writes what `change` makes of it,
    /// under a lock each hook process takes for the same session, so two
    /// hooks never both read the record and the later write wins. None when
    /// the record cannot be locked.
    pub(super) fn update_turn<T>(
        &self,
        session: &str,
        change: impl FnOnce(Option<Turn>) -> (Option<Turn>, T),
    ) -> Option<T> {
        let key = Self::key(session)?;
        let folder = self.folder();
        fs::create_dir_all(&folder).ok()?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(format!("{key}.lock")))
            .ok()?;
        lock.lock().ok()?;
        let file = folder.join(format!("{key}.json"));
        let (changed, answer) = change(read(&file));
        if let Some(turn) = changed {
            atomic_json(&file, &turn).ok()?;
        }
        Some(answer)
    }
}
