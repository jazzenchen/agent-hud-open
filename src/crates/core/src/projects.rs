//! A session's project (Open's SessionProject): the Git repository its
//! folder is in, which its worktrees share, or the folder itself outside Git,
//! written with `~` as Open writes the id. Git's own pointers decide (`.git`,
//! `gitdir:`, `commondir`), never a folder's name or a worktree's location.
use std::{
    cmp::Ordering,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
};

mod desktop;
pub(crate) use desktop::AgentProjects;

pub use agent_hud_agents::claude::started::started_in;

/// The id of the sessions of no folder.
pub const UNASSIGNED: &str = "unassigned";

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// The project of a session's folder, by its id; none for a session of no folder.
pub fn project_id(cwd: Option<&str>) -> Option<String> {
    let cwd = cwd.filter(|cwd| !cwd.is_empty())?;
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(id) = cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(cwd)
        .cloned()
    {
        return Some(id);
    }
    let id = abbreviate(&repository(&expand(cwd)));
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(cwd.to_owned(), id.clone());
    Some(id)
}

/// A filter's entry as a project id: `unassigned` as it is, a folder (with
/// `~` or without) as the project it is in, so a layout written with raw
/// folders still matches.
pub fn normalize(entry: &str) -> String {
    if entry == UNASSIGNED {
        return entry.into();
    }
    project_id(Some(entry)).unwrap_or_else(|| UNASSIGNED.into())
}

/// Projects as Finder orders their ids, the sessions of no folder last.
pub fn compare(a: &Option<String>, b: &Option<String>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, _) => Ordering::Greater,
        (_, None) => Ordering::Less,
        (Some(a), Some(b)) => natural(a, b),
    }
}

fn expand(path: &str) -> PathBuf {
    match (path.strip_prefix('~'), home()) {
        (Some(rest), Some(home))
            if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') =>
        {
            home.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(path),
    }
}

fn abbreviate(path: &Path) -> String {
    if let Some(home) = home() {
        if let Ok(rest) = path.strip_prefix(&home) {
            let rest = rest.to_string_lossy();
            return if rest.is_empty() {
                "~".into()
            } else {
                format!("~/{rest}")
            };
        }
    }
    path.to_string_lossy().into_owned()
}

/// The folder a list puts a session under: the one it was started in, however
/// far its agent has gone since and whatever other folders are listed. One
/// started in a Git worktree is listed with the repository, and so is one
/// whose folder is gone, as a worktree's is once its work is done.
///
/// Logs in Claude Code's form, Qoder's among them, tell where the agent is at
/// each line, so `cwd` is the last of those; where they are kept tells the
/// start. Every other agent names one folder for
/// the session itself, and that is its `cwd`.
pub fn listed_folder(source: &str, cwd: Option<&str>, log: &Path) -> Option<String> {
    let cwd = cwd.filter(|cwd| !cwd.is_empty())?;
    let started = agent_hud_agents::transcript::claude_lines(source)
        .then(|| started_in(cwd, log))
        .flatten();
    let started = started.unwrap_or(cwd);
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let lock = || cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(folder) = lock().get(started).cloned() {
        return Some(folder);
    }
    let path = expand(started);
    let folder = if path.is_dir() && !in_worktree(&path) {
        started.to_owned()
    } else {
        // A home kept in Git is no project of what was in it.
        match repository(&path) {
            above if above == path || Some(&above) == home().as_ref() => started.to_owned(),
            above => {
                let above = above.to_string_lossy();
                // As Windows writes a path it has resolved.
                above.strip_prefix(r"\\?\").unwrap_or(&above).to_owned()
            }
        }
    };
    lock().insert(started.to_owned(), folder.clone());
    Some(folder)
}

/// Whether a folder is in a worktree linked to a repository elsewhere.
fn in_worktree(path: &Path) -> bool {
    let start = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let top = start.ancestors().find(|above| above.join(".git").exists());
    top.is_some_and(|top| top.join(".git").is_file() && repository(&start) != top)
}

/// The repository a folder is in, through its worktree's `commondir`; a
/// submodule or a separate Git directory, which have none, stays its own
/// project; a folder outside Git is its own.
fn repository(path: &Path) -> PathBuf {
    let start = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut directory = start.clone();
    loop {
        let marker = directory.join(".git");
        if marker.is_dir() {
            return directory;
        }
        if marker.is_file() {
            let Some(pointer) = std::fs::read_to_string(&marker).ok().and_then(|text| {
                text.trim()
                    .strip_prefix("gitdir:")
                    .map(|rest| rest.trim().to_owned())
            }) else {
                return start;
            };
            let git = resolve(&pointer, &directory);
            let Ok(common) = std::fs::read_to_string(git.join("commondir")) else {
                return directory;
            };
            let common = resolve(common.trim(), &git);
            return if common.file_name().is_some_and(|name| name == ".git") {
                common.parent().map(Path::to_path_buf).unwrap_or(common)
            } else {
                common
            };
        }
        match directory.parent() {
            Some(parent) if parent != directory => directory = parent.to_path_buf(),
            _ => return start,
        }
    }
}

fn resolve(pointer: &str, relative_to: &Path) -> PathBuf {
    let path = relative_to.join(pointer);
    std::fs::canonicalize(&path).unwrap_or(path)
}

/// Finder's order of names: case-insensitive, runs of digits by their value.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let digits = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut run = String::new();
                    while let Some(c) = chars.peek().copied().filter(char::is_ascii_digit) {
                        run.push(c);
                        chars.next();
                    }
                    run
                };
                let (x, y) = (digits(&mut a), digits(&mut b));
                let (tx, ty) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let order = tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_listed_where_it_was_started() {
        let root = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(root.path()).unwrap();
        let repo = root.join("dev/shop");
        std::fs::create_dir_all(repo.join(".git/worktrees/feature")).unwrap();
        std::fs::create_dir_all(repo.join("api/src")).unwrap();
        let tree = root.join("trees/feature");
        std::fs::create_dir_all(&tree).unwrap();
        let pointer = repo.join(".git/worktrees/feature");
        std::fs::write(
            tree.join(".git"),
            format!("gitdir: {}\n", pointer.display()),
        )
        .unwrap();
        std::fs::write(pointer.join("commondir"), "../..\n").unwrap();
        let text = |path: &Path| path.to_str().unwrap().to_owned();
        // A log Claude Code keeps for a session started in `started`.
        let log = |started: &Path| {
            let mark = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
            let name = text(started).chars().map(mark).collect::<String>();
            Path::new("projects").join(name).join("one.jsonl")
        };
        let listed = |source: &str, cwd: &Path, started: &Path| {
            let folder = listed_folder(source, Some(&text(cwd)), &log(started)).unwrap();
            let folder = folder.strip_prefix(r"\\?\").unwrap_or(&folder).to_owned();
            PathBuf::from(folder)
        };
        let plain = |path: &Path| {
            let path = text(path);
            PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(&path))
        };
        // Its agent went further in; started there, it is listed there.
        let api = repo.join("api");
        assert_eq!(listed("claude", &api.join("src"), &repo), plain(&repo));
        assert_eq!(listed("claude", &api.join("src"), &api), plain(&api));
        assert_eq!(listed("qoder", &api.join("src"), &repo), plain(&repo));
        assert_eq!(listed("codex", &api, &repo), plain(&api));
        assert_eq!(
            listed("codex", &root.join("dev"), &repo),
            plain(&root.join("dev"))
        );
        // A worktree's is its repository's, there or gone; a folder gone outside Git stays itself.
        assert_eq!(listed("codex", &tree, &tree), plain(&repo));
        let gone = repo.join(".claude/worktrees/done");
        assert_eq!(listed("claude", &gone.join("src"), &gone), plain(&repo));
        let lost = root.join("dev/lost");
        assert_eq!(listed("codex", &lost, &lost), plain(&lost));
        assert_eq!(listed_folder("codex", None, &lost), None);
    }

    #[test]
    fn worktrees_share_their_repository_and_projects_sort_as_finder_does() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("app");
        std::fs::create_dir_all(repo.join(".git/worktrees/feature")).unwrap();
        std::fs::create_dir_all(repo.join("src/deep")).unwrap();
        let tree = root.path().join("app-feature");
        std::fs::create_dir_all(&tree).unwrap();
        std::fs::write(
            tree.join(".git"),
            format!(
                "gitdir: {}\n",
                repo.join(".git/worktrees/feature").display()
            ),
        )
        .unwrap();
        std::fs::write(repo.join(".git/worktrees/feature/commondir"), "../..\n").unwrap();
        let module = root.path().join("module");
        std::fs::create_dir_all(root.path().join("separate-git")).unwrap();
        std::fs::create_dir_all(&module).unwrap();
        std::fs::write(module.join(".git"), "gitdir: ../separate-git\n").unwrap();
        let id = |path: &Path| project_id(Some(path.to_str().unwrap())).unwrap();
        let canonical = |path: &Path| abbreviate(&std::fs::canonicalize(path).unwrap());
        assert_eq!(id(&repo.join("src/deep")), canonical(&repo));
        assert_eq!(id(&tree), canonical(&repo));
        assert_eq!(id(&module), canonical(&module));
        assert_eq!(
            id(&root.path().join("app-feature")),
            normalize(&canonical(&tree))
        );
        assert_eq!(project_id(None), None);
        let mut ids = vec![
            None,
            Some("~/b10".to_owned()),
            Some("~/B2".to_owned()),
            Some("~/a".to_owned()),
        ];
        ids.sort_by(compare);
        assert_eq!(
            ids,
            [
                Some("~/a".to_owned()),
                Some("~/B2".to_owned()),
                Some("~/b10".to_owned()),
                None
            ]
        );
    }
}
