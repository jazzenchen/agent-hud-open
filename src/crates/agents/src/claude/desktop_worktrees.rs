//! The worktrees the Claude desktop app made, by its own list of them
//! (`git-worktrees.json`): only these go when it archives their session. One
//! made with git by hand, or by an agent, is not on it. Read only.
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// The largest list read.
const MOST_BYTES: u64 = 4 * 1024 * 1024;

type Stamp = (Option<SystemTime>, u64);

/// The app's tabs with a worktree, by each data folder's list as last read.
#[derive(Clone, Default)]
pub(super) struct Worktrees(HashMap<PathBuf, (Stamp, HashSet<String>)>);

impl Worktrees {
    /// Reads the lists in the app's data folders `bases` again where they
    /// changed.
    pub fn refresh(&mut self, bases: &[PathBuf]) {
        let mut read = HashMap::new();
        for base in bases {
            let file = base.join("git-worktrees.json");
            let meta = fs::symlink_metadata(&file);
            let Some(meta) = meta.ok().filter(|meta| meta.is_file()) else {
                continue;
            };
            let stamp = (meta.modified().ok(), meta.len());
            let kept = self.0.remove(&file).filter(|(old, _)| *old == stamp);
            let list = kept.unwrap_or_else(|| (stamp, leased(&file, meta.len())));
            read.insert(file, list);
        }
        self.0 = read;
    }

    /// Whether the app made a worktree for the tab `id` (`local_…`).
    pub fn has(&self, id: &str) -> bool {
        self.0.values().any(|(_, tabs)| tabs.contains(id))
    }
}

/// The tabs the list in `file` gives its worktrees to.
fn leased(file: &Path, bytes: u64) -> HashSet<String> {
    if bytes > MOST_BYTES {
        return HashSet::new();
    }
    let list = fs::read(file).ok();
    let list = list.and_then(|list| serde_json::from_slice::<Value>(&list).ok());
    let worktrees = list.as_ref().map(|list| &list["worktrees"]);
    worktrees
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|worktrees| worktrees.values())
        .filter_map(|worktree| worktree["leasedBy"].as_str())
        .map(str::to_owned)
        .collect()
}
