//! Messages left for a turn in progress whose client takes no steer from
//! outside, and what its steer hooks (`hooks::steer`) know of that turn. A
//! message waits in the hook channel's shared prompts folder, under
//! `prompts/codex--<thread>/`, and is claimed by the same routine as every
//! other there (`ClaudeChannel::take_where`): `takenAt` and `startedAt` when
//! the turn reads it, `cancelledAt` for a withdrawal asked for first,
//! `expiredAt` once its turn is over. The hooks write the turn they run in
//! (`turns/codex--<thread>.json`), so a message is left only for a turn whose
//! hooks run. They tell the turn that a message waits; the words stay in the
//! folder until the agent reads them with Agent HUD's own tool.
//!
//! A message belongs to the turn it was left for (its file's `turn`): once
//! that turn ended it is neither told nor read, so a correction never reaches
//! later work. What was told is a marker made once beside it (`<id>.told`,
//! `.reminded`, `.again`), so several hooks of one turn tell each message once.
mod calls;
mod on;
mod telling;
mod turn;
mod waiting;

use crate::claude_plugin::{millis, valid_name, write_json, ClaudeChannel, PromptState};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(crate) use turn::Turn;

/// How a message left for a turn stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Steered {
    Waiting,
    /// The turn with this id read it.
    Read(String),
    /// Withdrawn before its turn read it.
    Withdrawn,
    /// Its turn ended, or it is gone, without reading it.
    Missed,
    /// Its turn ended without reading it, and this caller ended it: the
    /// words it was left with to queue instead (`leave_queueing`). Told to
    /// that one caller only, so they are queued once.
    Unread(String),
}

/// A message its turn now reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub id: String,
    pub turn: String,
    pub text: String,
}

pub struct Steers {
    channel: ClaudeChannel,
}

impl Steers {
    /// `data` is the folder the hook channel is in, which the hooks write to.
    pub fn new(data: &Path) -> Self {
        Self {
            channel: ClaudeChannel::new(data.join("hook-channel")),
        }
    }

    /// The session's name in the hook channel: `codex--<thread>`, as the
    /// clients whose stop hooks take a message name theirs.
    fn key(session: &str) -> Option<String> {
        let key = format!("codex--{session}");
        (session.len() <= 116 && valid_name(session) && valid_name(&key)).then_some(key)
    }

    fn folder(&self) -> PathBuf {
        self.channel.directory().join("turns")
    }

    /// What the session's hooks last said of its turn.
    pub(crate) fn turn(&self, session: &str) -> Option<Turn> {
        read(&self.folder().join(format!("{}.json", Self::key(session)?)))
    }

    /// The session's turn in progress, while the client that runs its steer
    /// hooks still runs and steering through them is on: turned off, nothing
    /// waits for a turn any more.
    pub fn in_progress(&self, session: &str) -> Option<String> {
        self.on()?;
        self.turn(session)
            .filter(|turn| turn.ended.is_none() && turn.client.runs())
            .map(|turn| turn.id)
    }

    /// A turn whose hooks this test process runs.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn begin_here(&self, session: &str, turn: &str) {
        let me = crate::hooks::rewake::Process::of(std::process::id() as i32);
        assert!(self.begin(session, turn, (me, me), i64::MAX));
    }

    /// Leaves `text` for the session's turn in progress; that turn's id, or
    /// None when no turn whose steer hooks run is in progress.
    pub fn leave(
        &self,
        session: &str,
        id: &str,
        text: &str,
        now: SystemTime,
    ) -> Result<Option<String>, crate::delivery::Failure> {
        self.leave_queueing(session, id, text, None, now)
    }

    /// `leave`, with the words (`queue`) to queue should its turn end
    /// without reading it, kept in its file until then.
    pub fn leave_queueing(
        &self,
        session: &str,
        id: &str,
        text: &str,
        queue: Option<&str>,
        now: SystemTime,
    ) -> Result<Option<String>, crate::delivery::Failure> {
        let (Some(key), Some(turn)) = (Self::key(session), self.in_progress(session)) else {
            return Ok(None);
        };
        let file = self.channel.prompt(&key, id)?;
        if file.exists() {
            return Err(crate::claude_plugin::Refusal::IdentityConflict.into());
        }
        let at = millis(now);
        let lifetime = crate::claude_plugin::PROMPT_LIFETIME.as_millis() as u64;
        let mut left = json!({"id":id,"text":text,"at":at,"expiresAt":at.saturating_add(lifetime),"asUser":false,"turn":turn});
        if let Some(queue) = queue {
            left["queue"] = json!(queue);
        }
        write_json(&file, &left)?;
        Ok(Some(turn))
    }

    /// The messages waiting for the session's turn in progress, oldest
    /// first, now read: claimed as every message in the folder is. A caller
    /// that says its turn (`turn`) reads only that turn's.
    /// A read named `call` that was asked again (its answer was lost) gets
    /// what that call read the first time, and claims nothing more.
    pub fn read(&self, session: &str, turn: Option<&str>, call: Option<&str>) -> Vec<Reading> {
        if let Some(earlier) = call
            .map(|call| self.read_by(Some(session), call))
            .filter(|earlier| !earlier.is_empty())
        {
            return earlier;
        }
        let (Some(key), Some(current)) = (Self::key(session), self.in_progress(session)) else {
            return Vec::new();
        };
        if turn.is_some_and(|turn| turn != current) {
            return Vec::new();
        }
        let now = SystemTime::now();
        let mine = |value: &Value| value["turn"] == current.as_str();
        // Read before a compaction: there again for the turn to read.
        let again = self
            .left(&key)
            .into_iter()
            .filter(|(id, value)| {
                mine(value)
                    && value.get("takenAt").is_some()
                    && fs::remove_file(self.marker(&key, id, "again")).is_ok()
            })
            .filter_map(|(id, value)| Some((id, value["text"].as_str()?.to_owned())));
        let read = again
            .chain(
                self.channel
                    .take_where(&key, now, None, mine)
                    .unwrap_or_default(),
            )
            .map(|(id, text)| Reading {
                id,
                turn: current.clone(),
                text,
            })
            .collect::<Vec<_>>();
        if let Some(call) = call {
            self.name_read(&key, &read, call);
        }
        read
    }

    /// How the message stands. One whose turn is over unread is now expired
    /// in its file, as the folder's other messages are once their time ends;
    /// the caller that expired it gets the words to queue, if it has any.
    pub fn state(&self, session: &str, id: &str, now: SystemTime) -> Steered {
        let Some(key) = Self::key(session) else {
            return Steered::Missed;
        };
        let Some((state, turn)) = self.read_state(&key, id, now) else {
            return Steered::Missed;
        };
        match state {
            PromptState::Waiting | PromptState::CancelRequested
                if self.in_progress(session).as_deref() == Some(turn.as_str()) =>
            {
                Steered::Waiting
            }
            PromptState::Waiting | PromptState::CancelRequested | PromptState::Expired => {
                match self.settle(&key, id, "expiredAt", now) {
                    // The turn took it first.
                    false => self.state_now(&key, id, now),
                    true => self
                        .queue_of(&key, id)
                        .map_or(Steered::Missed, Steered::Unread),
                }
            }
            _ => self.state_now(&key, id, now),
        }
    }

    /// Withdraws `id` unless its turn read it first: settled at once, since
    /// no other claimer of its folder would.
    pub fn cancel(&self, session: &str, id: &str) -> Result<Steered, crate::delivery::Failure> {
        let key = Self::key(session)
            .ok_or_else(|| crate::delivery::Failure::InvalidInput("identity".into()))?;
        let now = SystemTime::now();
        self.settle(&key, id, "cancelledAt", now);
        Ok(self.state_now(&key, id, now))
    }

    /// The message's state as its file says, and the turn it was left for.
    fn read_state(&self, key: &str, id: &str, now: SystemTime) -> Option<(PromptState, String)> {
        let value = read::<Value>(&self.channel.prompt(key, id).ok()?)?;
        let turn = value["turn"].as_str()?.to_owned();
        Some((self.channel.state(key, id, now).ok()??.0, turn))
    }

    /// The words a message was left with to queue should its turn not read it.
    fn queue_of(&self, key: &str, id: &str) -> Option<String> {
        let value = read::<Value>(&self.channel.prompt(key, id).ok()?)?;
        value["queue"].as_str().map(str::to_owned)
    }

    /// How the message stands with nothing more written.
    fn state_now(&self, key: &str, id: &str, now: SystemTime) -> Steered {
        match self.read_state(key, id, now) {
            Some((PromptState::Taken | PromptState::Started, turn)) => Steered::Read(turn),
            Some((PromptState::Cancelled, _)) => Steered::Withdrawn,
            Some((PromptState::Waiting | PromptState::CancelRequested, _)) => Steered::Waiting,
            _ => Steered::Missed,
        }
    }

    /// Ends `id` unread with `field` (`expiredAt`, `cancelledAt`) as a claim
    /// does: only the one that makes its `<id>.claim` writes, so a turn that
    /// reads it at the same moment either has it or does not. False when it
    /// was read or ended already.
    fn settle(&self, key: &str, id: &str, field: &str, now: SystemTime) -> bool {
        let Ok(file) = self.channel.prompt(key, id) else {
            return false;
        };
        let ended = |value: &Value| {
            [
                "takenAt",
                "startedAt",
                "cancelledAt",
                "expiredAt",
                "refused",
            ]
            .iter()
            .any(|key| value.get(*key).is_some())
        };
        if read::<Value>(&file).is_none_or(|value| ended(&value))
            || crate::os::private_file(&file.with_extension("claim"), true).is_err()
        {
            return false;
        }
        // Read again under the claim: nothing else writes it now.
        let Some(mut value) = read::<Value>(&file) else {
            return false;
        };
        value[field] = json!(millis(now));
        write_json(&file, &value).is_ok()
    }

    /// The session's messages left for a turn, with their ids, oldest first.
    fn left(&self, key: &str) -> Vec<(String, Value)> {
        let mut found = fs::read_dir(self.channel.directory().join("prompts").join(key))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let id = path
                    .file_name()?
                    .to_str()?
                    .strip_suffix(".json")?
                    .to_owned();
                valid_name(&id).then_some(())?;
                let value = read::<Value>(&path)?;
                value["turn"].is_string().then_some((id, value))
            })
            .collect::<Vec<_>>();
        found.sort_by(|a, b| (a.1["at"].as_u64(), &a.0).cmp(&(b.1["at"].as_u64(), &b.0)));
        found
    }
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

#[cfg(test)]
pub(crate) mod tests;
