//! What a turn was told of its messages: a marker made once beside each
//! (`<id>.told`, `.reminded`, `.again`).
use super::Steers;
use std::{fs, path::PathBuf};

impl Steers {
    /// The ids of the turn's messages it was not told of yet, now told.
    pub(crate) fn tell(&self, session: &str, turn: &str) -> Vec<String> {
        self.claim(session, turn, |key, id, waits| {
            waits && self.mark(key, id, "told")
        })
    }

    /// As its turn ends: the messages it was not told of, and those it was
    /// told of and has not read, each of these once more.
    pub(crate) fn tell_at_end(&self, session: &str, turn: &str) -> Vec<String> {
        self.claim(session, turn, |key, id, waits| {
            waits && (self.mark(key, id, "told") || self.mark(key, id, "reminded"))
        })
    }

    /// The turn's context was compacted, and what it read or was told may be
    /// gone with it: each of its messages may be read again.
    pub(crate) fn tell_again(&self, session: &str) -> Vec<String> {
        let Some(turn) = self.in_progress(session) else {
            return Vec::new();
        };
        self.claim(session, &turn, |key, id, waits| {
            if !waits {
                self.mark(key, id, "again");
            }
            self.mark(key, id, "told");
            true
        })
    }

    /// The turn's messages that `claimed` picks: told of it with whether it
    /// still waits (neither read, withdrawn nor expired).
    fn claim(
        &self,
        session: &str,
        turn: &str,
        claimed: impl Fn(&str, &str, bool) -> bool,
    ) -> Vec<String> {
        let Some(key) = Self::key(session) else {
            return Vec::new();
        };
        self.left(&key)
            .into_iter()
            .filter(|(id, value)| {
                let over = ["takenAt", "cancelledAt", "expiredAt", "refused"]
                    .iter()
                    .any(|field| value.get(*field).is_some())
                    || self.marker(&key, id, "cancel").exists();
                let read = value.get("takenAt").is_some();
                value["turn"] == turn && (!over || read) && claimed(&key, id, !over)
            })
            .map(|(id, _)| id)
            .collect()
    }

    pub(super) fn marker(&self, key: &str, id: &str, mark: &str) -> PathBuf {
        self.channel
            .directory()
            .join("prompts")
            .join(key)
            .join(format!("{id}.{mark}"))
    }
    /// Makes the marker; false when it was there.
    pub(super) fn mark(&self, key: &str, id: &str, mark: &str) -> bool {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.marker(key, id, mark))
            .is_ok()
    }
}
