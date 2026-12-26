//! Short-lived cache for [`super::programs::programs`] lookups so repeated
//! discovery passes do not rescan `PATH` on every poll while still noticing
//! moved/updated executables (#231), manual path edits, explicit refreshes,
//! and newly installed binaries after an initial miss.
use super::Programs;
use crate::os::{self, Environment};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex, OnceLock, PoisonError,
    },
    time::{Duration, Instant, SystemTime},
};

const PROGRAMS_CACHE_TTL: Duration = Duration::from_secs(30);
const RACY_DIR_WINDOW: Duration = Duration::from_secs(2);

type CacheKey = (PathBuf, Vec<(String, String)>, String);

struct CachedPrograms {
    generation: u64,
    checked_at: Instant,
    value: Programs,
    watch_dirs: Vec<(PathBuf, Option<SystemTime>)>,
    racy: bool,
}

static GENERATION: AtomicU64 = AtomicU64::new(0);
static CACHE: OnceLock<Mutex<HashMap<CacheKey, CachedPrograms>>> = OnceLock::new();
#[cfg(test)]
static LOOKUPS: AtomicU64 = AtomicU64::new(0);

fn cache() -> &'static Mutex<HashMap<CacheKey, CachedPrograms>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn forget() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

#[cfg(test)]
pub(super) fn lookup_count() -> u64 {
    LOOKUPS.load(Ordering::Relaxed)
}

pub(super) fn get_or_lookup(
    home: &Path,
    env: &Environment,
    name: &str,
    lookup: impl FnOnce() -> Programs,
) -> Programs {
    let generation = GENERATION.load(Ordering::Relaxed);
    let key: CacheKey = (home.to_path_buf(), env_fingerprint(env), name.to_owned());
    if let Some(cached) = cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
        .filter(|entry| entry_valid(entry, generation))
        .map(|entry| entry.value.clone())
    {
        return cached;
    }
    #[cfg(test)]
    LOOKUPS.fetch_add(1, Ordering::Relaxed);
    let result = lookup();
    let (watch_dirs, racy) = if result.found.is_empty() {
        let stamps: Vec<(PathBuf, Option<SystemTime>)> =
            watch_dirs_for(home, env, name, &result.looked)
                .into_iter()
                .map(|dir| {
                    let mtime = dir_mtime(&dir);
                    (dir, mtime)
                })
                .collect();
        let racy = stamps.iter().any(|(_, mtime)| is_racy_mtime(*mtime));
        (stamps, racy)
    } else {
        (Vec::new(), false)
    };
    if GENERATION.load(Ordering::Relaxed) == generation {
        cache()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                key,
                CachedPrograms {
                    generation,
                    checked_at: Instant::now(),
                    value: result.clone(),
                    watch_dirs,
                    racy,
                },
            );
    }
    result
}

fn dir_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

fn is_racy_mtime(mtime: Option<SystemTime>) -> bool {
    let Some(mtime) = mtime else {
        return false;
    };
    match SystemTime::now().duration_since(mtime) {
        Ok(age) => age < RACY_DIR_WINDOW,
        Err(_) => true,
    }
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

fn watch_dirs_for(home: &Path, env: &Environment, name: &str, looked: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut dirs = Vec::new();
    let mut push = |dir: PathBuf| {
        let key = dir.to_string_lossy().to_ascii_lowercase();
        if seen.insert(key) {
            dirs.push(dir);
        }
    };
    for path in looked {
        if let Some(parent) = path.parent() {
            push(parent.to_path_buf());
        }
    }
    for dir in os::extra_program_watch_dirs(home, env, name) {
        push(dir);
    }
    dirs
}

fn entry_valid(entry: &CachedPrograms, generation: u64) -> bool {
    if entry.generation != generation || entry.checked_at.elapsed() >= PROGRAMS_CACHE_TTL {
        return false;
    }
    if !entry.value.found.is_empty() {
        return entry
            .value
            .found
            .iter()
            .all(|program| os::engine_executable(&program.path));
    }
    !entry.racy
        && entry
            .watch_dirs
            .iter()
            .all(|(dir, prev)| dir_mtime(dir) == *prev)
}
