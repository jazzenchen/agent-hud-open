//! Exact listing folders shared by all clients. Never grant launch or file access here.
use super::{expand, home};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
    time::SystemTime,
};

#[derive(Deserialize)]
struct State {
    #[serde(rename = "local-projects")]
    projects: HashMap<String, Project>,
}
#[derive(Deserialize)]
struct Project {
    #[serde(rename = "rootPaths", default)]
    roots: Vec<String>,
}

#[derive(Default)]
pub(crate) struct AgentProjects {
    codex: HashMap<PathBuf, (SystemTime, Vec<String>)>,
    pub(crate) roots: BTreeSet<PathBuf>,
}

impl AgentProjects {
    pub(crate) fn refresh(&mut self, providers: &[(PathBuf, &'static str)]) {
        let mut previous = std::mem::take(&mut self.codex);
        for (root, source) in providers {
            if *source != "codex" || !root.ends_with("sessions") {
                continue;
            }
            let path = root.with_file_name(".codex-global-state.json");
            let Ok(stamp) = path.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let old = previous.remove(&path);
            if let Some(entry) = old.filter(|(seen, _)| *seen == stamp) {
                self.codex.insert(path, entry);
            } else if let Some(state) = std::fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<State>(&bytes).ok())
            {
                self.codex.insert(
                    path,
                    (
                        stamp,
                        state.projects.into_values().flat_map(|p| p.roots).collect(),
                    ),
                );
            }
        }
    }

    pub(crate) fn saved(&self, claude: &HashSet<String>) -> BTreeSet<PathBuf> {
        claude
            .iter()
            .chain(self.codex.values().flat_map(|(_, folders)| folders))
            .filter(|s| !s.is_empty())
            .map(|s| expand(s))
            .collect()
    }

    pub(crate) fn exclude_tasks(roots: &mut BTreeSet<PathBuf>) {
        let Some(home) = home() else { return };
        let tasks = [
            home.join(".agenthud/sessions"),
            home.join("Agent HUD Tasks"),
        ];
        roots.retain(|path| !tasks.iter().any(|tasks| path.starts_with(tasks)));
    }

    pub(crate) fn contains(&self, folder: Option<&str>) -> bool {
        folder.is_some_and(|path| {
            self.roots.contains(std::path::Path::new(path))
                || (path.starts_with('~') && self.roots.contains(&expand(path)))
        })
    }

    pub(crate) fn matches(&self, row: &Value) -> bool {
        self.contains(row["folder"].as_str().or_else(|| row["cwd"].as_str()))
    }

    pub(crate) fn mark(&self, row: &mut Value) {
        row["agentProject"] = Value::Bool(self.matches(row));
    }
}
