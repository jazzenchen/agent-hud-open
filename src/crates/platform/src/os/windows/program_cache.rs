//! Short-lived cache for program lookups so repeated
//! discovery passes do not rescan `PATH` on every poll while still noticing
//! moved/updated executables (#231), manual path edits, explicit refreshes,
//! and newly installed binaries after an initial miss.
use crate::installs::Programs;
use crate::os::Environment;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant, SystemTime},
};

const PROGRAMS_CACHE_TTL: Duration = Duration::from_secs(30);
const RACY_DIR_WINDOW: Duration = Duration::from_secs(2);

type CacheKey = (PathBuf, Vec<(String, String)>, String);

type FileStamp = (u64, SystemTime, Option<SystemTime>);

struct CachedPrograms {
    checked_at: Instant,
    value: Programs,
    watch_dirs: Vec<(PathBuf, Option<SystemTime>)>,
    watch_files: Vec<(PathBuf, FileStamp)>,
}

#[derive(Default)]
struct ProgramCache {
    generation: u64,
    entries: HashMap<CacheKey, Arc<CachedPrograms>>,
}

static CACHE: OnceLock<Mutex<ProgramCache>> = OnceLock::new();
#[cfg(test)]
thread_local! {
    static LOOKUPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static WATCH: std::cell::RefCell<Option<(PathBuf, usize)>> = const { std::cell::RefCell::new(None) };
    static BEFORE_PUBLISH: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn before_publish(f: impl FnOnce() + 'static) {
    BEFORE_PUBLISH.replace(Some(Box::new(f)));
}

fn cache() -> &'static Mutex<ProgramCache> {
    CACHE.get_or_init(|| Mutex::new(ProgramCache::default()))
}

pub(crate) fn forget() {
    super::engines::forget_store_agy_cache();
    let mut cache = cache().lock().unwrap_or_else(PoisonError::into_inner);
    cache.generation += 1;
    cache.entries.clear();
}

#[cfg(test)]
pub(crate) fn lookup_count() -> u64 {
    LOOKUPS.get()
}

/// Scoped to one passive inventory. Different program names share their
/// search directories. Never carry a directory sample into the next pass.
#[derive(Default)]
pub(crate) struct Checks {
    generation: u64,
    dirs: HashMap<PathBuf, Option<SystemTime>>,
}

pub(crate) fn get_or_lookup(
    checks: &mut Checks,
    home: &Path,
    env: &Environment,
    name: &str,
    lookup: impl FnOnce() -> Programs,
) -> Programs {
    // Store packages, extension versions and in-app updates can change
    // without touching any of the directories on PATH. Their own discovery
    // mechanisms must see those changes on the next scan.
    if matches!(
        name,
        "codex" | "claude" | agent_hud_agents::antigravity::process::PROGRAM
    ) {
        return lookup();
    }
    let key: CacheKey = (home.to_path_buf(), env_fingerprint(env), name.to_owned());
    let (generation, cached) = {
        let cache = cache().lock().unwrap_or_else(PoisonError::into_inner);
        (cache.generation, cache.entries.get(&key).cloned())
    };
    if checks.generation != generation {
        checks.generation = generation;
        checks.dirs.clear();
    }
    if let Some(entry) = cached.filter(|entry| entry_valid(entry, checks)) {
        return entry.value.clone();
    }
    #[cfg(test)]
    LOOKUPS.set(LOOKUPS.get() + 1);
    let started = SystemTime::now();
    let result = lookup();
    if result.written.is_some() {
        return result;
    }
    // A hit in a later folder says nothing about an earlier, empty folder.
    // Watch both present and missing directories on hits and misses alike.
    let watch_dirs: Vec<_> = watch_dirs_for(&result.looked)
        .into_iter()
        .map(|dir| {
            let mtime = dir_mtime(&dir);
            (dir, mtime)
        })
        .collect();
    if watch_dirs.iter().any(|(_, mtime)| {
        mtime.is_some_and(|time| started.duration_since(time).unwrap_or_default() < RACY_DIR_WINDOW)
    }) {
        return result;
    }
    let mut watch_files = Vec::new();
    for file in &result.found {
        let path = &file.path;
        let Some(stamp) = file_stamp(path).filter(|stamp| stamp.1 <= started) else {
            return result;
        };
        watch_files.push((path.clone(), stamp));
    }
    #[cfg(test)]
    if let Some(before_publish) = BEFORE_PUBLISH.take() {
        before_publish();
    }
    let mut cache = cache().lock().unwrap_or_else(PoisonError::into_inner);
    // Check and publish under the lock used by forget. A scan started
    // before invalidation must never replace a fresh entry.
    if cache.generation == generation {
        if cache.entries.len() >= 256 {
            cache.entries.clear();
        }
        cache.entries.insert(
            key,
            Arc::new(CachedPrograms {
                checked_at: Instant::now(),
                value: result.clone(),
                watch_dirs,
                watch_files,
            }),
        );
    }
    result
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
    let file = std::fs::metadata(path).ok()?;
    if !file.is_file() {
        return None;
    }
    Some((file.len(), file.modified().ok()?, file.created().ok()))
}

#[cfg(test)]
pub(crate) fn count_directory_checks(path: &Path, read: impl FnOnce()) -> usize {
    WATCH.replace(Some((path.to_owned(), 0)));
    read();
    WATCH.take().unwrap().1
}

fn dir_mtime(path: &Path) -> Option<SystemTime> {
    #[cfg(test)]
    WATCH.with_borrow_mut(|watch| {
        if let Some((watched, count)) = watch {
            if watched == path {
                *count += 1;
            }
        }
    });
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

fn env_fingerprint(env: &Environment) -> Vec<(String, String)> {
    const RELEVANT: &[&str] = &[
        "PATH",
        "PATHEXT",
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "PROGRAMFILES",
        "PROGRAMFILES(X86)",
        "PNPM_HOME",
        "NVM_SYMLINK",
        "VOLTA_HOME",
        "FNM_MULTISHELL_PATH",
        "XDG_DATA_HOME",
        "XDG_CONFIG_HOME",
        "XDG_BIN_HOME",
        "CARGO_HOME",
        "BUN_INSTALL",
        "NVM_DIR",
        "ASDF_DATA_DIR",
        "MISE_DATA_DIR",
    ];
    let mut pairs: Vec<(String, String)> = env
        .iter()
        .filter(|(k, _)| RELEVANT.iter().any(|r| k.eq_ignore_ascii_case(r)))
        .map(|(k, v)| (k.to_ascii_uppercase(), v.clone()))
        .collect();
    pairs.sort();
    pairs
}

fn watch_dirs_for(looked: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    looked
        .iter()
        .filter_map(|path| path.parent())
        .filter(|dir| seen.insert(*dir))
        .map(Path::to_owned)
        .collect()
}

fn entry_valid(entry: &CachedPrograms, checks: &mut Checks) -> bool {
    entry.checked_at.elapsed() < PROGRAMS_CACHE_TTL
        && entry
            .watch_files
            .iter()
            .all(|(path, prev)| file_stamp(path) == Some(*prev))
        && entry.watch_dirs.iter().all(|(dir, prev)| {
            let stamp = match checks.dirs.get(dir) {
                Some(stamp) => *stamp,
                None => {
                    let stamp = dir_mtime(dir);
                    checks.dirs.insert(dir.clone(), stamp);
                    stamp
                }
            };
            stamp == *prev
        })
}
