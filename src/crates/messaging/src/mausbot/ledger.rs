//! Read the native usage ledger for the paired local MausBot environment.
use super::{api::LocalApi, Pairing};
use agent_hud_agents::mausbot::{usage::read_line, Turn};
use reqwest::Method;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

#[derive(Default)]
pub struct Ledger {
    home: Option<PathBuf>,
    files: BTreeMap<PathBuf, (u64, SystemTime)>,
    turns: Option<Arc<[Turn]>>,
}

impl Ledger {
    pub fn new(home: Option<PathBuf>) -> Self {
        Self {
            home: home.map(|home| home.join(".openmausbot")),
            ..Self::default()
        }
    }

    pub(super) fn read(&mut self, pairing: &Pairing) -> Option<Arc<[Turn]>> {
        let home = self.home.as_ref()?;
        // A loopback URL alone does not identify the directory that owns it.
        let local_id = fs::read_to_string(home.join("environment-id")).ok()?;
        let api = LocalApi::with_timeout(&pairing.url, Duration::from_millis(500)).ok()?;
        let remote: Value = api
            .request(Method::GET, ".well-known/openmausbot/environment")
            .send()
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .ok()?;
        if local_id.trim().is_empty() || remote["environmentId"] != local_id.trim() {
            return None;
        }

        let files = ledger_files(&home.join("usage"))?;
        if self.files != files || self.turns.is_none() {
            let mut turns = Vec::new();
            let mut seen = BTreeSet::new();
            for path in files.keys() {
                for (index, line) in BufReader::new(File::open(path).ok()?).lines().enumerate() {
                    let line = line.ok()?;
                    // The last JSON line can still be getting appended.
                    if let Some(turn) = read_line(&line, index) {
                        if seen.insert((turn.session.clone(), turn.id.clone())) {
                            turns.push(turn);
                        }
                    }
                }
            }
            turns.sort_by_key(|turn| turn.ended);
            self.files = files;
            self.turns = Some(turns.into());
        }
        self.turns.clone()
    }
}

fn ledger_files(directory: &Path) -> Option<BTreeMap<PathBuf, (u64, SystemTime)>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(BTreeMap::new()),
        Err(_) => return None,
    };
    let mut files = BTreeMap::new();
    for entry in entries {
        let entry = entry.ok()?;
        let path = entry.path();
        if !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                name.strip_suffix(".jsonl").is_some_and(|month| {
                    month.len() == 7
                        && chrono::NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
                            .is_ok()
                })
            })
            || !entry.file_type().ok()?.is_file()
        {
            continue;
        }
        let info = entry.metadata().ok()?;
        files.insert(path, (info.len(), info.modified().ok()?));
    }
    Some(files)
}
