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
    watch_codex_engines: Vec<(PathBuf, bool)>,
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

pub(crate) fn get_or_lookup(
    home: &Path,
    env: &Environment,
    name: &str,
    lookup: impl FnOnce() -> Programs,
) -> Programs {
    let key: CacheKey = (home.to_path_buf(), env_fingerprint(env), name.to_owned());
    let (generation, cached) = {
        let cache = cache().lock().unwrap_or_else(PoisonError::into_inner);
        (cache.generation, cache.entries.get(&key).cloned())
    };
    if let Some(entry) = cached.filter(|entry| entry_valid(entry)) {
        return entry.value.clone();
    }
    #[cfg(test)]
    LOOKUPS.set(LOOKUPS.get() + 1);
    let started = SystemTime::now();
    let mut watch_dirs = Vec::new();
    let mut watch_codex_engines = Vec::new();
    if name == "codex" {
        // Codex publishes a new version directory while old versions may remain.
        let dir = super::codex::runtime_cache(home, env);
        let mtime = dir_mtime(&dir);
        watch_dirs.push((dir, mtime));
        // A desktop install can add its bundled CLI without touching the runtime
        // directory or the CLI already on PATH. Record absent candidates too.
        let candidates = super::codex::desktop_candidates(home, env);
        watch_codex_engines.extend(candidates.map(|(_, engine)| {
            let exists = engine.is_file();
            (engine, exists)
        }));
    }
    let result = lookup();
    // Package registrations and extension versions need not change a PATH directory.
    if result.found.is_empty() && matches!(name, "agy" | "codex" | "claude") {
        return result;
    }
    if result.found.is_empty() {
        watch_dirs.extend(watch_dirs_for(&result.looked).into_iter().map(|dir| {
            let mtime = dir_mtime(&dir);
            (dir, mtime)
        }));
    }
    if watch_dirs.iter().any(|(_, mtime)| {
        mtime.is_some_and(|time| started.duration_since(time).unwrap_or_default() < RACY_DIR_WINDOW)
    }) {
        return result;
    }
    // Include rejected launchers: the same agy.cmd can switch between a
    // native CLI shim and an IDE launcher while both targets stay in place.
    let mut watch_files = Vec::new();
    let paths = result
        .found
        .iter()
        .chain(&result.elsewhere)
        .map(|program| &program.path)
        .chain(&result.others);
    for path in paths {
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
                watch_codex_engines,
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

fn dir_mtime(path: &Path) -> Option<SystemTime> {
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

fn entry_valid(entry: &CachedPrograms) -> bool {
    entry.checked_at.elapsed() < PROGRAMS_CACHE_TTL
        && entry
            .watch_files
            .iter()
            .all(|(path, prev)| file_stamp(path) == Some(*prev))
        && entry
            .watch_dirs
            .iter()
            .all(|(dir, prev)| dir_mtime(dir) == *prev)
        && entry
            .watch_codex_engines
            .iter()
            .all(|(path, existed)| path.is_file() == *existed)
}
