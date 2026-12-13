//! The agents that say in a file of their own which sessions they archived,
//! as no log of theirs does: DeepSeek Harness in its workspace, OpenClaw in
//! its session store, and Hermes, the Qoder app and WorkBuddy in their
//! databases. Each such file is read again when it changed, and names only
//! the sessions that are not simply listed: its log says of any other.
use super::{Named, OwnList, There};
use crate::{sqlite, Location};
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Where such a file is that lies beside no folder of the agent's logs.
pub static PLACES: [(&str, Location); 1] = [(
    "qoder",
    Location::app_data(&["com.qoder.app.stable"], QODER_APP),
)];

/// The Qoder app's own database. Its command line has none.
const QODER_APP: &str = "main.sqlite";

/// One agent's record.
struct Keeper {
    agent: &'static str,
    /// Its files for one folder of the agent's logs, or one of `PLACES`.
    files: fn(root: &Path) -> Vec<PathBuf>,
    /// The sessions one of them names, by the ids the lists have; None
    /// where it cannot be read now.
    read: fn(file: &Path) -> Option<Vec<(String, There)>>,
}

static KEEPERS: [Keeper; 5] = [
    Keeper {
        agent: "deepseek",
        files: |root| match root.ends_with("sessions") {
            true => beside(root, "storages/workspace.json"),
            false => Vec::new(),
        },
        read: |file| {
            let kept = json(file)?;
            let ids = kept["global"]["archivedSessionIds"].as_array();
            let ids = ids.into_iter().flatten().filter_map(Value::as_str);
            Some(archived("deepseek", ids.map(|id| (id.to_owned(), None))))
        },
    },
    Keeper {
        agent: "hermes",
        files: |home| {
            let profiles = entries(&home.join("profiles")).into_iter();
            let homes = profiles.chain([home.to_path_buf()]);
            homes.map(|home| home.join("state.db")).collect()
        },
        // It keeps no time, and no log of it changes as it archives one.
        read: |file| {
            let sql = "SELECT id FROM sessions WHERE archived<>0";
            let rows = rows(file, ("sessions", "archived"), sql)?;
            let ids = rows.iter().filter_map(|row| row[0].as_str());
            let id = |raw| crate::hermes::transcript::session_id(file, raw);
            Some(ids.map(|raw| (id(raw), There::Archived(None))).collect())
        },
    },
    Keeper {
        agent: "openclaw",
        files: |agents| {
            let agents = entries(agents).into_iter();
            // Since 2026.8 a database, which then goes over the file.
            let store = |agent: PathBuf| {
                let database = agent.join("agent/openclaw-agent.sqlite");
                match database.is_file() {
                    true => database,
                    false => agent.join("sessions/sessions.json"),
                }
            };
            agents.map(store).collect()
        },
        read: |file| {
            if file
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let store = json(file)?;
                let entries = store.as_object().into_iter().flatten();
                let ids = entries.filter_map(|(_, entry)| {
                    let at = entry["archivedAt"].as_i64()?;
                    Some((entry["sessionId"].as_str()?.to_owned(), Some(at)))
                });
                return Some(archived("openclaw", ids));
            }
            let sql = "SELECT current_session_id, archived_at FROM session_nodes WHERE archived_at IS NOT NULL";
            let rows = rows(file, ("session_nodes", "archived_at"), sql)?;
            let ids = rows
                .iter()
                .filter_map(|row| Some((row[0].as_str()?.to_owned(), row[1].as_i64())));
            Some(archived("openclaw", ids))
        },
    },
    Keeper {
        agent: "qoder",
        files: |place| match place.ends_with(QODER_APP) {
            true => vec![place.to_path_buf()],
            false => Vec::new(),
        },
        read: |file| {
            let sql = "SELECT session_id, archived_at, deleted_at IS NOT NULL FROM chat_sessions WHERE archived<>0 OR deleted_at IS NOT NULL";
            let rows = rows(file, ("chat_sessions", "archived"), sql)?;
            Some(told("qoder", &rows))
        },
    },
    Keeper {
        agent: "workbuddy",
        files: |root| beside(root, "workbuddy.db"),
        read: |file| {
            let sql = "SELECT id, NULL, deleted_at IS NOT NULL FROM sessions WHERE status='archived' OR deleted_at IS NOT NULL";
            let rows = rows(file, ("sessions", "deleted_at"), sql)?;
            Some(told("workbuddy", &rows))
        },
    },
];

/// When a file and, for a database, what is not in it yet were last written,
/// and their sizes. A database that is written to keeps that beside it
/// (`-wal`) for a while.
type Stamp = [Option<(SystemTime, u64)>; 2];

/// The lists these files make, each by its agent's id.
#[derive(Clone, Default)]
pub(super) struct Kept {
    /// What each file said last, and what it was then.
    files: HashMap<PathBuf, (&'static str, Stamp, Vec<(String, There)>)>,
    /// The files in `PLACES` on this computer.
    places: Vec<(PathBuf, &'static str)>,
    lists: HashMap<&'static str, OwnList>,
}

impl Kept {
    pub fn set_places(&mut self, places: Vec<(PathBuf, &'static str)>) {
        self.places = places;
    }

    pub fn of(&self, agent: &str) -> Option<&OwnList> {
        self.lists.get(agent)
    }

    /// Reads again what changed since last time; true when that archived a
    /// session, restored or deleted one.
    pub fn refresh(&mut self, roots: &[(PathBuf, &'static str)]) -> bool {
        let mut changed = BTreeSet::new();
        for keeper in &KEEPERS {
            let of =
                |(path, agent): &(PathBuf, &str)| (*agent == keeper.agent).then(|| path.clone());
            let roots = roots.iter().chain(&self.places).filter_map(of);
            let mut files = roots
                .flat_map(|root| (keeper.files)(&root))
                .collect::<Vec<_>>();
            files.sort_unstable();
            files.dedup();
            let gone = self
                .files
                .iter()
                .filter(|(file, (agent, ..))| *agent == keeper.agent && !files.contains(file));
            let gone = gone.map(|(file, _)| file.clone()).collect::<Vec<_>>();
            for file in gone {
                let before = self.files.remove(&file);
                if before.is_some_and(|(_, _, named)| !named.is_empty()) {
                    changed.insert(keeper.agent);
                }
            }
            for file in files {
                let stamp = stamp(&file);
                let known = self.files.get(&file);
                if known.map_or(stamp[0].is_none(), |(_, read, _)| *read == stamp) {
                    continue;
                }
                let named = match stamp[0] {
                    Some(_) => (keeper.read)(&file),
                    None => Some(Vec::new()),
                };
                // One being written is read next time.
                let Some(named) = named else { continue };
                if known.map_or(!named.is_empty(), |(_, _, before)| *before != named) {
                    changed.insert(keeper.agent);
                }
                self.files.insert(file, (keeper.agent, stamp, named));
            }
        }
        for agent in &changed {
            let own = self.files.values().filter(|(keeper, ..)| keeper == agent);
            let named = own.flat_map(|(_, _, named)| named).map(|(id, there)| {
                let named = Named {
                    there: *there,
                    above: None,
                    entry: None,
                };
                (id.clone(), named)
            });
            let list = OwnList {
                named: named.collect(),
            };
            self.lists.insert(agent, list);
        }
        !changed.is_empty()
    }
}

fn stamp(file: &Path) -> Stamp {
    let written = |path: &Path| {
        let meta = fs::metadata(path).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    };
    let mut log = file.as_os_str().to_owned();
    log.push("-wal");
    [written(file), written(Path::new(&log))]
}

fn beside(root: &Path, file: &str) -> Vec<PathBuf> {
    root.parent()
        .map(|home| home.join(file))
        .into_iter()
        .collect()
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

fn json(file: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

/// Rows of `sql`; none from a database of a version that has no such column.
fn rows(file: &Path, (table, column): (&str, &str), sql: &str) -> Option<Vec<Vec<Value>>> {
    let wait = Duration::from_millis(250);
    let known = "SELECT 1 FROM pragma_table_info(?1) WHERE name=?2";
    match sqlite::rows(file, known, &[table, column], wait)
        .ok()?
        .is_empty()
    {
        true => Some(Vec::new()),
        false => sqlite::rows(file, sql, &[], wait).ok(),
    }
}

fn archived(agent: &str, ids: impl Iterator<Item = (String, Option<i64>)>) -> Vec<(String, There)> {
    ids.map(|(id, at)| (format!("{agent}:{id}"), There::Archived(at)))
        .collect()
}

/// Rows of an id, when it was archived in milliseconds, and whether it was
/// deleted.
fn told(agent: &str, rows: &[Vec<Value>]) -> Vec<(String, There)> {
    let rows = rows.iter().filter_map(|row| {
        let there = match row[2].as_i64() {
            Some(0) => There::Archived(row[1].as_i64()),
            _ => There::Deleted,
        };
        Some((format!("{agent}:{}", row[0].as_str()?), there))
    });
    rows.collect()
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
