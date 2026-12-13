//! The sessions the person put away in Agent HUD. What is put away is Agent
//! HUD's own: it leaves every list here whether or not its client archives
//! it too, and is kept in `archived-sessions.json` beside the settings, not
//! in the ledger, which can be built again from the logs.
//!
//! A session comes back by the person's word, or by itself once something new
//! comes into it (`news`). Where its client can be told, the host tells it
//! both ways (`requests`): what is still to be told is kept here too, so a
//! client that has the session in use, or does not run now, is told later.
mod news;
mod requests;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::PathBuf,
};

use crate::LogHead;

/// The most sessions kept put away; the earliest put away go first.
const KEPT: usize = 5_000;
/// How long a client that could not be told now waits to be asked again.
const AGAIN_MS: i64 = 60_000;
/// How many parents up a sub-agent looks for a session put away.
const GENERATIONS: usize = 8;

/// A session, by its client's source and its id in the lists.
pub(crate) type Key = (String, String);

/// Where a session put away stands in its own client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum InClient {
    /// Agent HUD alone put it away: its client cannot be told.
    No,
    /// Its client was told and did not: Agent HUD alone put it away.
    Refused,
    /// Its client is still to archive it.
    Waiting,
    /// The same, as it has the session in use.
    InUse,
    /// The same, as it does not run.
    NotRunning,
    /// Its client archived it too.
    Archived,
}

/// What a session was doing when it was put away, which decides what is new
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
    /// Back in the lists, and kept only until its client knows.
    #[serde(default)]
    pub back: bool,
    pub client: InClient,
    /// When its client was last asked and could not do it.
    #[serde(default)]
    pub tried_ms: i64,
    /// Whether its log has told, since launch, that its client has it
    /// archived: once that log says otherwise, it was restored there.
    #[serde(skip)]
    pub seen: bool,
    /// Its row as it was (`requests::shown`), for the list of what is put
    /// away: its log may have left the ledger since.
    #[serde(default)]
    pub shown: Value,
}

impl Put {
    fn key(&self) -> Key {
        (self.source.clone(), self.id.clone())
    }
    /// Whether its client is still to be told.
    fn owed(&self) -> bool {
        match self.client {
            InClient::No | InClient::Refused => false,
            InClient::Waiting | InClient::InUse | InClient::NotRunning => !self.back,
            InClient::Archived => self.back,
        }
    }
}

/// What came of telling a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Told {
    Done,
    /// It has the session in use: to be asked again, as after the next two.
    InUse,
    NotRunning,
    Later,
    /// It never will.
    Refused,
}

pub(crate) struct Archive {
    file: PathBuf,
    rows: BTreeMap<Key, Put>,
    revision: u64,
}

impl Archive {
    /// What `file` keeps; a row nobody can read is left out.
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
            revision: 0,
        }
    }

    /// Bumped with every change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The sessions put away now.
    pub fn away(&self) -> impl Iterator<Item = &Put> {
        self.rows.values().filter(|put| !put.back)
    }

    pub fn is_away(&self, source: &str, id: &str) -> bool {
        self.get(source, id).is_some_and(|put| !put.back)
    }

    /// When the person put it away, in milliseconds.
    pub fn put_at(&self, source: &str, id: &str) -> Option<i64> {
        let put = self.get(source, id).filter(|put| !put.back)?;
        Some(put.at_ms)
    }

    fn get(&self, source: &str, id: &str) -> Option<&Put> {
        self.rows.get(&(source.to_owned(), id.to_owned()))
    }

    /// Puts sessions away. One on its way back is put away again.
    pub fn put(&mut self, puts: Vec<Put>) -> Result<(), String> {
        self.change(|rows| {
            for put in puts {
                match rows.get_mut(&put.key()) {
                    Some(kept) if !kept.back => {}
                    // Its client still has it archived.
                    Some(kept) => {
                        *kept = Put {
                            client: kept.client,
                            ..put
                        }
                    }
                    None => {
                        rows.insert(put.key(), put);
                    }
                }
            }
            while rows.len() > KEPT {
                let earliest = rows.values().min_by_key(|put| put.at_ms).map(Put::key);
                let Some(key) = earliest else { break };
                rows.remove(&key);
            }
        })
    }

    /// Brings sessions back into the lists. One its client archived too is
    /// kept until that client has restored it.
    pub fn bring_back(&mut self, keys: &[Key]) -> Result<(), String> {
        self.change(|rows| {
            for key in keys {
                let Some(put) = rows.get_mut(key) else {
                    continue;
                };
                if put.client == InClient::Archived {
                    put.back = true;
                    put.tried_ms = 0;
                } else {
                    rows.remove(key);
                }
            }
        })
    }

    /// Forgets sessions their own client restored: they are listed again, and
    /// nobody is to be told.
    fn forget(&mut self, keys: &[Key]) -> Result<(), String> {
        self.change(|rows| {
            for key in keys {
                rows.remove(key);
            }
        })
    }

    /// Notes that the logs of `keys` tell their clients archived them.
    fn saw(&mut self, keys: &[Key]) {
        for key in keys {
            if let Some(put) = self.rows.get_mut(key) {
                put.seen = true;
            }
        }
    }

    /// Takes in what came of asking clients at `now`: of each session,
    /// whether it was to be archived (else restored) and what came of it.
    pub fn told(&mut self, answers: &[(Key, bool, Told)], now: i64) -> Result<(), String> {
        self.change(|rows| {
            for (key, archived, told) in answers {
                tell(rows, key, *archived, *told, now);
            }
        })
    }

    /// Makes one change and saves it; one that cannot be saved is not made.
    fn change(&mut self, make: impl FnOnce(&mut BTreeMap<Key, Put>)) -> Result<(), String> {
        let before = self.rows.clone();
        make(&mut self.rows);
        if let Err(error) = self.save() {
            self.rows = before;
            return Err(error);
        }
        self.revision = self.revision.wrapping_add(1);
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

    /// Which of `logs` are put away, each sub-agent with the session it
    /// belongs to, and which are back though their client still has them
    /// archived.
    pub fn marks(&self, logs: &[&LogHead]) -> Marks {
        let mut marks = Marks::default();
        if self.rows.is_empty() {
            return marks;
        }
        let parents = logs
            .iter()
            .filter_map(|log| {
                let parent = log.live.parent_id.as_deref()?;
                Some(((log.source.as_str(), log.id.as_str()), parent))
            })
            .collect::<std::collections::HashMap<_, _>>();
        for log in logs {
            let source = log.source.as_str();
            let mut id = log.id.as_str();
            for _ in 0..GENERATIONS {
                if self.is_away(source, id) {
                    marks.away.insert(log.path.clone());
                    break;
                }
                let Some(parent) = parents.get(&(source, id)) else {
                    break;
                };
                id = parent;
            }
            if self.get(source, &log.id).is_some_and(|put| put.back) {
                marks.back.insert(log.path.clone());
            }
        }
        marks
    }
}

/// Takes in what came of asking the client of `key` to archive it
/// (`archived`) or to restore it.
fn tell(rows: &mut BTreeMap<Key, Put>, key: &Key, archived: bool, told: Told, now: i64) {
    let Some(put) = rows.get_mut(key) else {
        // It came back while its client was being told: that client
        // is now to restore it.
        if archived && told == Told::Done {
            let (source, id) = key.clone();
            rows.insert(
                key.clone(),
                Put {
                    source,
                    id,
                    at_ms: now,
                    doing: Doing::Idle,
                    back: true,
                    client: InClient::Archived,
                    tried_ms: 0,
                    seen: false,
                    shown: Value::Null,
                },
            );
        }
        return;
    };
    match (archived, told) {
        (_, Told::InUse | Told::NotRunning | Told::Later) => {
            put.tried_ms = now;
            // A client still to restore it has it archived, whatever keeps it.
            if archived {
                put.client = match told {
                    Told::InUse => InClient::InUse,
                    Told::NotRunning => InClient::NotRunning,
                    _ => InClient::Waiting,
                };
            }
        }
        (true, Told::Done) => put.client = InClient::Archived,
        (true, Told::Refused) => put.client = InClient::Refused,
        // Restored, or its client knows no such session any more.
        (false, _) if put.back => {
            rows.remove(key);
        }
        (false, _) => put.client = InClient::Waiting,
    }
}

/// What the directory takes from the archive, by log.
#[derive(Default)]
pub(crate) struct Marks {
    away: HashSet<PathBuf>,
    back: HashSet<PathBuf>,
}

impl Marks {
    /// Whether the person put `head` away here.
    pub fn away(&self, head: &LogHead) -> bool {
        self.away.contains(&head.path)
    }
    /// Whether the person brought it back while its client still has it
    /// archived.
    pub fn back(&self, head: &LogHead) -> bool {
        self.back.contains(&head.path)
    }
}

#[cfg(test)]
mod tests;
