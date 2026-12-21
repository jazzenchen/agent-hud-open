//! What Agent HUD archives itself. A session its own agent archived is
//! archived here too, and listed again once that agent restores it: the
//! agent's word is the only one (`directory::told`). `archived-sessions.json`
//! beside the settings keeps the rest alone: the sessions the person archived
//! in Agent HUD whose agent cannot archive them, would not, or is still to
//! do it (`requests`). It is no part of the ledger, which can be built again
//! from the logs.
//!
//! A session kept here comes back by the person's word, or by itself once
//! something new comes into it (`news`).
mod news;
mod requests;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::PathBuf,
};

use crate::LogHead;

/// The most sessions kept; the earliest archived go first.
const KEPT: usize = 5_000;
/// How long an agent that could not do it now waits to be asked again; twice
/// as long each time it has the session in use, up to `DOUBLED` times.
const AGAIN_MS: i64 = 60_000;
const DOUBLED: u32 = 2;
/// How long an agent's answer stands for its session's log, which is read
/// seconds after it.
const ANSWERED_MS: i64 = 300_000;
/// How many parents up a sub-agent looks for an archived session.
const GENERATIONS: usize = 8;

/// A session, by its agent's source and its id in the lists.
pub(crate) type Key = (String, String);

/// Why Agent HUD keeps an archived session itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum InClient {
    /// Its agent has no way to archive it, or the person left it out.
    No,
    /// Its agent would not.
    Refused,
    /// Its agent is still to archive it.
    Waiting,
    /// The same, as it has the session in use.
    InUse,
    /// The same, as it does not run.
    NotRunning,
}

/// What a session was doing when it was archived, which decides what is new
/// in it afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Doing {
    /// Nothing: any message since is new.
    Idle,
    /// A turn: its end is new, its words on the way there are not.
    Working,
    /// The turn that asked for this: its end is no news either.
    Asking,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Put {
    pub source: String,
    pub id: String,
    pub at_ms: i64,
    pub doing: Doing,
    pub client: InClient,
    /// Why its agent did not, as a code the windows word or in its words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// When its agent was last asked and could not do it.
    #[serde(default)]
    pub tried_ms: i64,
    /// How often in a row it had the session in use.
    #[serde(default)]
    pub tries: u32,
}

impl Put {
    fn key(&self) -> Key {
        (self.source.clone(), self.id.clone())
    }
    /// Whether its agent is still to archive it.
    fn owed(&self) -> bool {
        !matches!(self.client, InClient::No | InClient::Refused)
    }
    /// When its agent is asked again.
    fn due(&self) -> i64 {
        self.tried_ms + (AGAIN_MS << self.tries.saturating_sub(1).min(DOUBLED))
    }
}

/// What came of asking an agent (`delivery::Came`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "came", rename_all = "camelCase")]
pub(crate) enum Came {
    Done,
    Later {
        why: Why,
        #[serde(default)]
        said: Option<String>,
    },
    Refused {
        #[serde(default)]
        said: Option<String>,
    },
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Why {
    InUse,
    NotRunning,
    NoAnswer,
}

pub(crate) struct Archive {
    file: PathBuf,
    rows: BTreeMap<Key, Put>,
    /// What agents answered just now, archived or restored, and when: their
    /// own lists and their sessions' logs may not tell it yet.
    answered: HashMap<Key, (bool, i64)>,
}

impl Archive {
    /// What `file` keeps; a row nobody can read is left out, one an agent
    /// archived among them, which an earlier version kept too.
    pub fn load(file: PathBuf) -> Self {
        let rows = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<Value>>(&bytes).ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|row| serde_json::from_value::<Put>(row).ok())
            .map(|put| (put.key(), put))
            .collect();
        Self {
            file,
            rows,
            answered: HashMap::new(),
        }
    }

    /// The row kept of `head`'s session, whatever its agent says since.
    pub fn kept(&self, head: &LogHead) -> Option<&Put> {
        if self.rows.is_empty() {
            return None;
        }
        self.rows.get(&(head.source.clone(), head.id.clone()))
    }

    /// Whether its agent just answered that it archived `head`'s session, or
    /// restored it, and when.
    fn answer(&self, head: &LogHead) -> Option<(bool, i64)> {
        if self.answered.is_empty() {
            return None;
        }
        let key = (head.source.clone(), head.id.clone());
        self.answered.get(&key).copied()
    }

    /// Return only the new entries that survived the size limit and save.
    fn put(&mut self, puts: Vec<Put>) -> Result<Vec<Key>, String> {
        let mut added = Vec::new();
        self.change(|rows| {
            for put in puts {
                if let std::collections::btree_map::Entry::Vacant(entry) = rows.entry(put.key()) {
                    added.push(entry.key().clone());
                    entry.insert(put);
                }
            }
            while rows.len() > KEPT {
                let earliest = rows.values().min_by_key(|put| put.at_ms).map(Put::key);
                let Some(key) = earliest else { break };
                rows.remove(&key);
            }
        })?;
        added.retain(|key| self.rows.contains_key(key));
        Ok(added)
    }

    /// Keeps these no longer.
    fn forget(&mut self, keys: &[Key]) -> Result<(), String> {
        self.change(|rows| rows.retain(|key, _| !keys.contains(key)))
    }

    /// Takes in what came of asking agents at `now`: of each session,
    /// whether it was to be archived (else restored) and what came of it.
    /// What an agent archived is its own to keep from then on.
    fn told(&mut self, answers: Vec<(Key, bool, Came)>, now: i64) -> Result<(), String> {
        self.change(|rows| {
            for (key, archived, came) in &answers {
                if *came == Came::Done {
                    rows.remove(key);
                } else if let Some(put) = rows.get_mut(key).filter(|_| *archived) {
                    put.take_in(came, now);
                }
            }
        })?;
        let done = answers
            .into_iter()
            .filter(|(_, _, came)| *came == Came::Done);
        self.answered
            .extend(done.map(|(key, archived, _)| (key, (archived, now))));
        Ok(())
    }

    /// Makes one change and saves it; one that cannot be saved is not made.
    fn change(&mut self, make: impl FnOnce(&mut BTreeMap<Key, Put>)) -> Result<(), String> {
        let before = self.rows.clone();
        make(&mut self.rows);
        if let Err(error) = self.save() {
            self.rows = before;
            return Err(error);
        }
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let rows = self.rows.values().collect::<Vec<_>>();
        let bytes = serde_json::to_vec(&rows).map_err(|error| error.to_string())?;
        let temporary = self.file.with_extension("json.tmp");
        fs::write(&temporary, bytes)
            .and_then(|()| fs::rename(&temporary, &self.file))
            .map_err(|error| error.to_string())
    }

    /// Which of `logs` are kept here, each sub-agent with the session it
    /// belongs to, and what their agents answered just now.
    pub fn marks(&self, logs: &[&LogHead]) -> Marks {
        let mut marks = Marks::default();
        if self.rows.is_empty() && self.answered.is_empty() {
            return marks;
        }
        let parents = logs
            .iter()
            .filter_map(|log| {
                let parent = log.live.parent_id.as_deref()?;
                Some(((log.source.as_str(), log.id.as_str()), parent))
            })
            .collect::<HashMap<_, _>>();
        let kept = self
            .rows
            .keys()
            .map(|(source, id)| (source.as_str(), id.as_str()))
            .collect::<HashSet<_>>();
        for log in logs {
            let source = log.source.as_str();
            let mut id = log.id.as_str();
            for _ in 0..GENERATIONS {
                if kept.contains(&(source, id)) {
                    marks.here.insert(log.path.clone());
                    break;
                }
                let Some(parent) = parents.get(&(source, id)) else {
                    break;
                };
                id = parent;
            }
            if let Some(answer) = self.answer(log) {
                marks.answered.insert(log.path.clone(), answer);
            }
        }
        marks
    }
}

impl Put {
    /// Keeps what came of asking its agent to archive it, which it did not.
    fn take_in(&mut self, came: &Came, now: i64) {
        self.tried_ms = now;
        self.tries = match came {
            Came::Later {
                why: Why::NotRunning,
                ..
            } => 0,
            _ => self.tries.saturating_add(1),
        };
        (self.client, self.said) = match came {
            Came::Done => return,
            Came::Later { why, said } => (
                match why {
                    Why::InUse => InClient::InUse,
                    Why::NotRunning => InClient::NotRunning,
                    Why::NoAnswer => InClient::Waiting,
                },
                said.clone(),
            ),
            Came::Refused { said } => (InClient::Refused, said.clone()),
            Came::Unsupported => (InClient::No, None),
        };
    }
}

/// What the directory takes from the archive, by log.
#[derive(Default)]
pub(crate) struct Marks {
    here: HashSet<PathBuf>,
    answered: HashMap<PathBuf, (bool, i64)>,
}

impl Marks {
    /// Whether Agent HUD keeps `head`'s session archived itself.
    pub fn here(&self, head: &LogHead) -> bool {
        self.here.contains(&head.path)
    }
    /// Whether its agent archived it just now (true) or restored it, and
    /// when, before anything of the agent's tells so.
    pub fn answered(&self, head: &LogHead) -> Option<(bool, i64)> {
        self.answered.get(&head.path).copied()
    }
}

#[cfg(test)]
mod tests;
