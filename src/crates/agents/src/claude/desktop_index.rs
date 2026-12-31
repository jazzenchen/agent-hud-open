//! The Claude desktop app's session index: archived sessions, tabs, Project workers, answer boxes.
use super::answer_box::ClaudeAnswerBox;
use super::desktop_worktrees::Worktrees;
use super::read_file::{read, ReadFiles};
use super::transcript::uuid;
use crate::sessions::{Above, Entry, Link, Named, OwnList, There};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Default)]
pub struct ClaudeDesktopIndex {
    /// What the app says of each session it has a tab of: open in a tab or
    /// archived, and the session it was started from within the app (its
    /// `spawnedFrom`) or opened beside (the same with `btw`). One it started
    /// is a session its owner talks to like any other, not a sub-agent.
    pub list: OwnList,
    pub project_roots: HashSet<String>,
    pub targets: HashMap<String, Value>,
    /// Active Code Project child workers keyed by the CLI session UUID. An
    /// Unknown value deliberately blocks falling back to the Local tab.
    pub project_workers: HashMap<String, ClaudeDesktopProjectWorker>,
    /// The next-step box the app drew itself under a session's answer, by
    /// the Claude Code session id: its words are kept nowhere else.
    pub answer_boxes: HashMap<String, ClaudeAnswerBox>,
    /// When the person last brought each session's tab to the front, in
    /// milliseconds (`lastFocusedAt`), by the Claude Code session id. A
    /// session open in two tabs has no one time. No part of what `refresh`
    /// says changed: it changes as the person moves between tabs, and no
    /// list depends on it.
    pub focused: HashMap<String, i64>,
    /// Each metadata file as last read, so a pass re-reads only the files that
    /// changed (agent-hud-native-open ClaudeDesktopSessions keeps the same
    /// cache): the tab it records, None for a file that is no such record.
    files: ReadFiles<Option<DesktopTab>>,
    worktrees: Worktrees,
    /// The app's data folders the host's platform names, read along with
    /// Application Support under each provider home.
    bases: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaudeDesktopProjectWorker {
    Identified { ccr_session_id: String },
    Unknown,
}

/// The tab's kind, its own id, the Claude Code session it holds and whether
/// it is archived.
#[derive(Clone)]
struct DesktopTab {
    kind: &'static str,
    stem: String,
    cli_id: String,
    root: Option<String>,
    archived: bool,
    archived_at: Option<i64>,
    project_worker: Option<ClaudeDesktopProjectWorker>,
    /// The tab that started this one, by that tab's own id.
    started_by: Option<String>,
    /// The tab this one is a side chat of, by that tab's own id.
    beside: Option<String>,
    /// It names a worktree of its own.
    worktree: bool,
    /// It works in the checkout of the tab that started it, which keeps it.
    shares: bool,
    /// The app archives it along with the tab it was started from, once it
    /// has finished or where both share a worktree.
    goes_along: bool,
    /// The next-step box the app drew under its latest answer.
    answer_box: Option<ClaudeAnswerBox>,
    /// When the person last brought it to the front.
    focused_at: Option<i64>,
}

impl ClaudeDesktopIndex {
    /// Also reads the app's metadata from these folders.
    pub fn set_bases(&mut self, bases: Vec<PathBuf>) {
        self.bases = bases;
    }
    /// Reads the desktop app's session metadata again, every collection pass
    /// as Open does, and says whether the archive or the tabs changed.
    pub fn refresh(&mut self, provider_roots: &[(PathBuf, &'static str)]) -> bool {
        // The platform supplies this computer's own base, even with a custom
        // CLAUDE_CONFIG_DIR. Consulting process HOME here would also read the
        // developer's real tabs in every isolated index, including tests.
        let mac_base = Path::new("Library/Application Support/Claude");
        let inferred = provider_roots
            .iter()
            .filter(|(_, source)| *source == "claude")
            .filter_map(|(root, _)| root.parent()?.parent())
            .map(|home| home.join(mac_base));
        let mut bases = Vec::new();
        for base in inferred.chain(self.bases.iter().cloned()) {
            if bases.contains(&base) {
                continue;
            }
            let third_party = base
                .ends_with(mac_base)
                .then(|| base.with_file_name("Claude-3p"));
            bases.push(base);
            if let Some(other) = third_party {
                if !bases.contains(&other) {
                    bases.push(other);
                }
            }
        }
        self.worktrees.refresh(&bases);
        let mut files = HashMap::new();
        for base in bases {
            for (folder, kind) in [
                ("claude-code-sessions", "claude-desktop"),
                ("local-agent-mode-sessions", "claude-cowork"),
            ] {
                for path in desktop_metadata_files(&base.join(folder)) {
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 1024 * 1024
                    {
                        continue;
                    }
                    let kept = self.files.remove(&path);
                    let tab = |bytes: &[u8]| desktop_tab(&path, kind, bytes);
                    if let Some(file) = read(&path, &meta, kept, tab) {
                        files.insert(path, file);
                    }
                }
            }
        }
        self.files = files;
        let mut project_roots = HashSet::new();
        let mut open: HashSet<&str> = HashSet::new();
        let mut targets: HashMap<String, Value> = HashMap::new();
        let mut ambiguous: HashSet<String> = HashSet::new();
        let mut project_workers: HashMap<String, ClaudeDesktopProjectWorker> = HashMap::new();
        let mut ambiguous_project_workers = HashSet::new();
        let mut paths = self.files.keys().collect::<Vec<_>>();
        paths.sort();
        for path in &paths {
            let Some(tab) = &self.files[*path].says else {
                continue;
            };
            if !tab.archived {
                open.insert(&tab.cli_id);
                let target = json!({"kind": tab.kind, "id": tab.stem});
                if targets
                    .get(&tab.cli_id)
                    .is_some_and(|existing| existing != &target)
                {
                    ambiguous.insert(tab.cli_id.clone());
                }
                targets.insert(tab.cli_id.clone(), target);
                if tab.kind == "claude-desktop" {
                    if let Some(root) = &tab.root {
                        project_roots.insert(root.clone());
                    }
                    if let Some(worker) = &tab.project_worker {
                        match project_workers.get(&tab.cli_id) {
                            Some(existing) if existing != worker => {
                                ambiguous_project_workers.insert(tab.cli_id.clone());
                            }
                            None => {
                                project_workers.insert(tab.cli_id.clone(), worker.clone());
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        targets.retain(|id, _| !ambiguous.contains(id));
        // A starter is named by its tab; the session it holds is looked up
        // among all the tabs, archived ones too.
        let sessions: HashMap<&str, &str> = self
            .files
            .values()
            .filter_map(|file| file.says.as_ref())
            .map(|tab| (tab.stem.as_str(), tab.cli_id.as_str()))
            .collect();
        let mut named: HashMap<String, Named> = HashMap::new();
        for tab in paths
            .iter()
            .filter_map(|path| self.files[*path].says.as_ref())
        {
            // One open in a tab is listed, whatever its archived tabs say.
            if tab.archived && open.contains(tab.cli_id.as_str()) {
                continue;
            }
            let link = match &tab.beside {
                Some(beside) => Some((beside, Link::SideChat)),
                None => tab.started_by.as_ref().map(|by| (by, Link::Started)),
            };
            let above = link
                .filter(|_| !ambiguous.contains(&tab.cli_id))
                .and_then(|(stem, link)| Some((*sessions.get(stem.as_str())?, link)))
                .filter(|(id, _)| *id != tab.cli_id)
                .map(|(id, link)| Above {
                    source: super::AGENT.id.to_owned(),
                    id: id.to_owned(),
                    link,
                });
            let there = match tab.archived {
                true => There::Archived(tab.archived_at),
                false => There::Listed,
            };
            // One open in several tabs has no one entry to ask the app about.
            let entry =
                (tab.kind == "claude-desktop" && !ambiguous.contains(&tab.cli_id)).then(|| Entry {
                    id: tab.stem.clone(),
                    worktree: !tab.shares && (tab.worktree || self.worktrees.has(&tab.stem)),
                    goes_along: tab.goes_along,
                });
            let known = named.entry(tab.cli_id.clone()).or_insert(Named {
                there,
                above: None,
                entry: entry.clone(),
            });
            // Archived from several tabs: since the latest.
            if let (There::Archived(at), There::Archived(other)) = (&mut known.there, there) {
                if other > *at {
                    (*at, known.entry) = (other, entry);
                }
            }
            known.above = known.above.take().or(above);
        }
        // A session open in two tabs has no one box.
        let answer_boxes: HashMap<String, ClaudeAnswerBox> = self
            .files
            .values()
            .filter_map(|file| file.says.as_ref())
            .filter(|tab| !tab.archived && !ambiguous.contains(&tab.cli_id))
            .filter_map(|tab| Some((tab.cli_id.clone(), tab.answer_box.clone()?)))
            .collect();
        let mut focused: HashMap<String, i64> = HashMap::new();
        let tabs = self.files.values().filter_map(|file| file.says.as_ref());
        for tab in tabs.filter(|tab| !tab.archived && !ambiguous.contains(&tab.cli_id)) {
            if let Some(at) = tab.focused_at {
                let latest = focused.entry(tab.cli_id.clone()).or_insert(at);
                *latest = (*latest).max(at);
            }
        }
        self.focused = focused;
        for id in &ambiguous {
            if project_workers.contains_key(id) {
                ambiguous_project_workers.insert(id.clone());
            }
        }
        for id in ambiguous_project_workers {
            project_workers.insert(id, ClaudeDesktopProjectWorker::Unknown);
        }
        let changed = project_roots != self.project_roots
            || named != self.list.named
            || targets != self.targets
            || project_workers != self.project_workers
            || answer_boxes != self.answer_boxes;
        self.project_roots = project_roots;
        self.list.named = named;
        self.targets = targets;
        self.project_workers = project_workers;
        self.answer_boxes = answer_boxes;
        changed
    }
}

/// Exactly `<root>/<organization>/<account>/local_*.json`; symlinked
/// folders are not followed.
fn desktop_metadata_files(root: &Path) -> Vec<PathBuf> {
    let folders = |path: &Path| {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                fs::symlink_metadata(path)
                    .is_ok_and(|meta| meta.is_dir() && !meta.file_type().is_symlink())
            })
            .collect::<Vec<_>>()
    };
    let mut found = Vec::new();
    for organization in folders(root) {
        for account in folders(&organization) {
            for file in fs::read_dir(&account).into_iter().flatten().flatten() {
                let path = file.path();
                let stem = path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("");
                if path.extension().and_then(|ext| ext.to_str()) == Some("json")
                    && stem.strip_prefix("local_").is_some_and(uuid)
                {
                    found.push(path);
                }
            }
        }
    }
    found
}

/// The tab a metadata file records: only its ids, archive flag, box and
/// focus time are read.
fn desktop_tab(path: &Path, kind: &'static str, bytes: &[u8]) -> Option<DesktopTab> {
    let stem = path.file_stem()?.to_str()?.to_owned();
    let value = serde_json::from_slice::<Value>(bytes).ok()?;
    if value["sessionId"].as_str() != Some(stem.as_str()) {
        return None;
    }
    let cli_id = value["cliSessionId"]
        .as_str()
        .filter(|id| uuid(id))?
        .to_owned();
    let project_worker = (kind == "claude-desktop"
        && value["remoteControlSpawn"]["projectThreadChild"] == true)
        .then(|| {
            value["remoteControlSpawn"]["ccrSessionId"]
                .as_str()
                .filter(|id| ccr_session_id(id))
                .map(|ccr_session_id| ClaudeDesktopProjectWorker::Identified {
                    ccr_session_id: ccr_session_id.to_owned(),
                })
                .unwrap_or(ClaudeDesktopProjectWorker::Unknown)
        });
    Some(DesktopTab {
        kind,
        stem,
        cli_id,
        root: value["originCwd"]
            .as_str()
            .or_else(|| value["cwd"].as_str())
            .filter(|root| {
                // The app creates scratch-workspaces alongside claude-code-sessions.
                !path.ancestors().nth(4).is_some_and(|base| {
                    Path::new(root).starts_with(base.join("scratch-workspaces"))
                })
            })
            .map(str::to_owned),
        archived: value["isArchived"] == true,
        archived_at: value["archiveSetAtMs"].as_i64(),
        project_worker,
        // A side chat or a fork is its owner's own branch of a session, not
        // one that session started.
        started_by: (value["spawnedFrom"]["btw"] != true
            && value["spawnedFrom"]["userFork"] != true)
            .then(|| value["spawnedFrom"]["sessionId"].as_str())
            .flatten()
            .filter(|id| id.strip_prefix("local_").is_some_and(uuid))
            .map(str::to_owned),
        beside: (value["spawnedFrom"]["btw"] == true)
            .then(|| value["spawnedFrom"]["sessionId"].as_str())
            .flatten()
            .filter(|id| id.strip_prefix("local_").is_some_and(uuid))
            .map(str::to_owned),
        worktree: value["worktreePath"].is_string()
            || value["folderWorktrees"]
                .as_array()
                .is_some_and(|extra| !extra.is_empty()),
        shares: value["spawnedFrom"]["sharedCheckout"] == true,
        goes_along: value["spawnedFrom"]["sideSession"] == true
            && value["lineageDetached"] != true
            && value["isStarred"] != true,
        answer_box: (kind == "claude-desktop")
            .then(|| ClaudeAnswerBox::read(&value["answerBox"]))
            .flatten(),
        focused_at: (kind == "claude-desktop")
            .then(|| value["lastFocusedAt"].as_i64())
            .flatten(),
    })
}

fn ccr_session_id(value: &str) -> bool {
    value.strip_prefix("cse_").is_some_and(|suffix| {
        (6..=120).contains(&suffix.len())
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

/// The desktop tab kind a Claude Code session's client opens in: the
/// desktop app's Code tab, or Cowork (agent-hud-native-open
/// ClaudeSessionOrigins.desktopHost). `client` is the session's client as
/// `naming::clients::client_name` names it.
pub fn desktop_kind(client: Option<&str>) -> Option<&'static str> {
    match client {
        Some("Claude Code Desktop" | "claude-desktop-3p") => Some("claude-desktop"),
        Some("local-agent") => Some("claude-cowork"),
        _ => None,
    }
}
