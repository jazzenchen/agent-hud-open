//! The worktrees the Claude desktop app made, by its own list of them
//! (`git-worktrees.json`): only these go when it archives their session. One
//! made with git by hand, or by an agent, is not on it. Read only.
use super::read_file::{read, ReadFiles};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

/// The largest list read.
const MOST_BYTES: u64 = 4 * 1024 * 1024;

/// The app's tabs with a worktree, by each data folder's list as last read.
#[derive(Clone, Default)]
pub(super) struct Worktrees(ReadFiles<HashSet<String>>);

impl Worktrees {
    /// Reads the lists in the app's data folders `bases` again where they
    /// changed.
    pub fn refresh(&mut self, bases: &[PathBuf]) {
        let mut lists = HashMap::new();
        for base in bases {
            let file = base.join("git-worktrees.json");
            let meta = fs::symlink_metadata(&file);
            let small = |meta: &fs::Metadata| meta.is_file() && meta.len() <= MOST_BYTES;
            let Some(meta) = meta.ok().filter(small) else {
                continue;
            };
            let kept = self.0.remove(&file);
            if let Some(list) = read(&file, &meta, kept, leased) {
                lists.insert(file, list);
            }
        }
        self.0 = lists;
    }

    /// Whether the app made a worktree for the tab `id` (`local_…`).
    pub fn has(&self, id: &str) -> bool {
        self.0.values().any(|list| list.says.contains(id))
    }
}

/// The tabs the list in `bytes` gives its worktrees to.
fn leased(bytes: &[u8]) -> HashSet<String> {
    let list = serde_json::from_slice::<Value>(bytes).ok();
    let worktrees = list.as_ref().map(|list| &list["worktrees"]);
    worktrees
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|worktrees| worktrees.values())
        .filter_map(|worktree| worktree["leasedBy"].as_str())
        .map(str::to_owned)
        .collect()
}
