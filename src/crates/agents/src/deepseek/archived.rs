//! The sessions DeepSeek Harness has archived. Its transcripts do not tell:
//! it keeps their ids in `storages/workspace.json` beside its `sessions`,
//! with no time. A session it does not name there is listed.
use crate::sessions::{Named, OwnList, There};
use serde_json::Value;
use std::{collections::HashMap, fs, path::PathBuf, time::SystemTime};

type Stamp = Option<(SystemTime, u64)>;

#[derive(Clone, Default)]
pub struct ArchivedSessions {
    files: HashMap<PathBuf, (Stamp, Vec<String>)>,
    pub list: OwnList,
}

impl ArchivedSessions {
    /// Reads again what changed beside `roots` since last time; true when
    /// that archived a session or restored one.
    pub fn refresh(&mut self, roots: &[(PathBuf, &'static str)]) -> bool {
        let homes = roots
            .iter()
            .filter(|(path, source)| *source == super::AGENT.id && path.ends_with("sessions"))
            .filter_map(|(path, _)| path.parent());
        let mut changed = false;
        for home in homes {
            let file = home.join("storages").join("workspace.json");
            let stamp = fs::metadata(&file)
                .ok()
                .and_then(|meta| Some((meta.modified().ok()?, meta.len())));
            let known = self.files.get(&file);
            if known.map_or(stamp.is_none(), |(read, _)| *read == stamp) {
                continue;
            }
            let ids = match stamp {
                Some(_) => read(&file),
                None => Some(Vec::new()),
            };
            // One being written is read next time.
            let Some(ids) = ids else { continue };
            changed |= known.map_or(!ids.is_empty(), |(_, before)| *before != ids);
            self.files.insert(file, (stamp, ids));
        }
        if changed {
            let named = self.files.values().flat_map(|(_, ids)| ids).map(|id| {
                let named = Named {
                    there: There::Archived(None),
                    above: None,
                    entry: None,
                };
                (format!("{}:{id}", super::AGENT.id), named)
            });
            self.list.named = named.collect();
        }
        changed
    }
}

fn read(file: &std::path::Path) -> Option<Vec<String>> {
    let kept = serde_json::from_slice::<Value>(&fs::read(file).ok()?).ok()?;
    let ids = kept["global"]["archivedSessionIds"].as_array();
    let ids = ids.into_iter().flatten().filter_map(Value::as_str);
    Some(ids.map(str::to_owned).collect())
}
