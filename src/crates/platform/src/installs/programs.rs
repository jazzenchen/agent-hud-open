//! Where a client's command line is: the path set in Settings, or the
//! host's places, the shell's `PATH` and editors' extensions.
use super::{
    commands_of, extensions::extension_programs, Given, Problem, Program, Programs, Source,
};
use crate::os::{self, Environment};
use std::{
    collections::{hash_map::DefaultHasher, BTreeMap, HashMap},
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        OnceLock, PoisonError, RwLock,
    },
    time::{Duration, Instant},
};

static MANUAL: RwLock<BTreeMap<String, PathBuf>> = RwLock::new(BTreeMap::new());
static SHELL_PATH: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());
static SHELL_VARIABLES: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());
static READS: AtomicU64 = AtomicU64::new(0);
static CACHE_GENERATION: AtomicU64 = AtomicU64::new(0);

const PROGRAMS_CACHE_TTL: Duration = Duration::from_secs(30);
const PROGRAMS_CACHE_LIMIT: usize = 128;

const PATH_ENV_KEYS: &[&str] = &[
    "PATH",
    "HOME",
    "USERPROFILE",
    "LOCALAPPDATA",
    "APPDATA",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "PNPM_HOME",
    "NVM_SYMLINK",
    "VOLTA_HOME",
    "FNM_MULTISHELL_PATH",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "CARGO_HOME",
    "BUN_INSTALL",
    "NPM_CONFIG_PREFIX",
];

#[derive(Clone, PartialEq, Eq, Hash)]
struct ProgramCacheKey {
    home: PathBuf,
    name: String,
    generation: u64,
    env_hash: u64,
}

struct ProgramCacheEntry {
    cached_at: Instant,
    programs: Programs,
}

fn programs_cache() -> &'static RwLock<HashMap<ProgramCacheKey, ProgramCacheEntry>> {
    static CACHE: OnceLock<RwLock<HashMap<ProgramCacheKey, ProgramCacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub(super) fn clear_cache() {
    CACHE_GENERATION.fetch_add(1, Ordering::AcqRel);
    programs_cache()
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

fn env_fingerprint(env: &Environment) -> u64 {
    let mut relevant: Vec<(String, &str)> = env
        .iter()
        .filter_map(|(key, value)| {
            let upper = key.to_ascii_uppercase();
            PATH_ENV_KEYS
                .contains(&upper.as_str())
                .then_some((upper, value.as_str()))
        })
        .collect();
    relevant.sort_unstable();
    let mut hasher = DefaultHasher::new();
    relevant.hash(&mut hasher);
    hasher.finish()
}

/// Takes the program paths saved in Settings (`programPaths`: client id to
/// path). A client's path stands for each command line its descriptor names.
pub fn set_program_paths(saved: &serde_json::Value) {
    let mut manual = BTreeMap::new();
    for (client, path) in saved.as_object().into_iter().flatten() {
        let Some(path) = path.as_str().filter(|path| !path.is_empty()) else {
            continue;
        };
        for command in commands_of(client) {
            manual.insert((*command).to_owned(), PathBuf::from(path));
        }
    }
    *MANUAL.write().unwrap_or_else(PoisonError::into_inner) = manual;
    clear_cache();
}

/// Reads what the shell sets again ([`super::refresh`]). A read that gives
/// nothing (the shell did not answer) keeps what was read before.
pub(super) fn read_shell() {
    let reading = os::shell_reading();
    if reading.path.is_empty() {
        return;
    }
    let mut kept = SHELL_PATH.write().unwrap_or_else(PoisonError::into_inner);
    if *kept != reading.path {
        *kept = reading.path;
        READS.fetch_add(1, Ordering::Relaxed);
        drop(kept);
        clear_cache();
    } else {
        drop(kept);
    }
    *SHELL_VARIABLES
        .write()
        .unwrap_or_else(PoisonError::into_inner) = reading.variables;
}

/// The variables that name where a client keeps its files, which Agent HUD
/// reads from its own environment to find them (`agents::location`).
const FOLDER_VARIABLES: &[&str] = &[
    "HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "GEMINI_CLI_HOME",
    "DSH_HOME",
    "PI_CODING_AGENT_DIR",
    "KIMI_CODE_HOME",
    "QWEN_HOME",
    "QWEN_RUNTIME_DIR",
    "COPILOT_HOME",
    "GROK_HOME",
    "HERMES_HOME",
    "CLINE_DIR",
    "CLINE_DATA_DIR",
    "CLINE_SESSION_DATA_DIR",
    "CODEBUDDY_CONFIG_DIR",
    "QODER_CONFIG_DIR",
    "QODERCN_CONFIG_DIR",
    "ZCODE_DATA_BASE_DIR",
    "MAVIS_DATA_DIR",
    "MINIMAX_DATA_DIR",
    "OPENCLAW_STATE_DIR",
    "GH_CONFIG_DIR",
];

/// What the person's shell sets on top of this app's own environment, for
/// the command lines Agent HUD starts: they then run as they would from a
/// terminal, with the sign-in or proxy only a start-up file names
/// (`ANTHROPIC_BASE_URL`, `ANTHROPIC_AUTH_TOKEN`, `HTTPS_PROXY`). The folders of
/// its `PATH` come first, then the variables. None before the shell answered,
/// or on a host whose shell sets none (Windows).
///
/// The folders Agent HUD finds the clients' files by stay as this app has
/// them ([`FOLDER_VARIABLES`]): a session started with another
/// `CLAUDE_CONFIG_DIR` would write where Agent HUD does not look.
pub fn shell_environment() -> Option<(Vec<PathBuf>, BTreeMap<String, String>)> {
    let mut variables = SHELL_VARIABLES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    variables.retain(|key, _| {
        !FOLDER_VARIABLES.contains(&key.as_str())
            && !key.starts_with("AGENTHUD_")
            && !key.starts_with("AGENT_HUD_")
    });
    if variables.is_empty() {
        return None;
    }
    let path = SHELL_PATH
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Some((path, variables))
}

/// How many times the shell's `PATH` was read and had changed: whoever
/// keeps an answer that stands on it (Settings' client list) looks again
/// when this moves.
pub fn shell_path_reads() -> u64 {
    READS.load(std::sync::atomic::Ordering::Relaxed)
}

pub(super) fn given(name: &str) -> Given {
    Given {
        manual: MANUAL
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
            .cloned(),
        path: SHELL_PATH
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone(),
    }
}

/// Where a client's command line is, as everything here takes it.
/// Results are cached briefly per `(home, env, name)` while every discovered
/// binary still exists on disk; explicit `refresh()` or path updates clear it.
pub fn programs(home: &Path, env: &Environment, name: &str) -> Programs {
    let key = ProgramCacheKey {
        home: home.to_path_buf(),
        name: name.to_owned(),
        generation: CACHE_GENERATION.load(Ordering::Acquire),
        env_hash: env_fingerprint(env),
    };
    let now = Instant::now();
    {
        let cache = programs_cache()
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = cache.get(&key) {
            if now.saturating_duration_since(entry.cached_at) < PROGRAMS_CACHE_TTL
                && entry
                    .programs
                    .found
                    .iter()
                    .all(|program| program.path.is_file())
            {
                return entry.programs.clone();
            }
        }
    }
    let result = programs_given(home, env, name, &given(name));
    let mut cache = programs_cache()
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    if cache.len() >= PROGRAMS_CACHE_LIMIT {
        cache
            .retain(|_, entry| now.saturating_duration_since(entry.cached_at) < PROGRAMS_CACHE_TTL);
        if cache.len() >= PROGRAMS_CACHE_LIMIT {
            cache.clear();
        }
    }
    if key.generation == CACHE_GENERATION.load(Ordering::Acquire) {
        cache.insert(
            key,
            ProgramCacheEntry {
                cached_at: now,
                programs: result.clone(),
            },
        );
    }
    result
}

/// [`programs`] with what the person adds stated, as tests do. A path set
/// in Settings is the only copy given: the one to run, unless nothing is
/// there to run, and then none is. What the lookup finds without it goes in
/// `elsewhere`.
pub fn programs_given(home: &Path, env: &Environment, name: &str, given: &Given) -> Programs {
    let found = looked_for(home, env, name, &given.path);
    let Some(manual) = &given.manual else {
        return found;
    };
    let problem = manual_problem(name, manual);
    let runs = !problem
        .as_ref()
        .is_some_and(|(kind, _)| kind.nothing_to_run());
    let mut looked = vec![manual.clone()];
    looked.extend(
        found
            .looked
            .into_iter()
            .filter(|place| !same_path(place, manual)),
    );
    Programs {
        found: runs
            .then(|| Program {
                path: manual.clone(),
                source: Source::Manual,
            })
            .into_iter()
            .collect(),
        seen: Vec::new(),
        others: Vec::new(),
        looked,
        problem,
        written: Some(manual.clone()),
        elsewhere: found
            .found
            .into_iter()
            .filter(|program| !same_path(&program.path, manual))
            .collect(),
    }
}

/// Where a command line is without a path set in Settings: `shell` is the
/// folders on the shell's `PATH` now.
fn looked_for(home: &Path, env: &Environment, name: &str, shell: &[PathBuf]) -> Programs {
    let mut out = Programs::default();
    // The shell's folders go after the app's own `PATH`, through the same
    // host rules (on Windows `.exe`, then what a `.cmd` shim starts).
    let mut path_dirs = os::path_entries(env);
    path_dirs.extend(shell.iter().cloned());
    let mut env = env.clone();
    if !shell.is_empty() {
        let key = env
            .keys()
            .find(|key| key.eq_ignore_ascii_case("PATH"))
            .cloned()
            .unwrap_or_else(|| "PATH".into());
        env.insert(key, os::joined_path(path_dirs.clone()));
    }
    let env = &env;
    // The host's own places, and which of them an app carries inside itself.
    let (places, carried) = os::engine_places(home, env, name);
    let mut take = |path: PathBuf, source: Option<Source>, seen: bool| {
        let out = &mut out;
        if out.looked.iter().any(|looked| same_path(looked, &path)) {
            return;
        }
        out.looked.push(path.clone());
        if os::engine_executable(&path) {
            if is_client(name, &path) {
                let source = source.unwrap_or_else(|| source_of(&path, &path_dirs, &carried));
                out.found.push(Program { path, source });
            } else {
                out.others.push(path);
            }
        } else if seen && os::discovered_executable(&path) {
            // On Windows this also says yes for `name.exe` or `name.cmd`
            // beside it, which were looked at above under their own names.
            let known = out.looked.iter().any(|looked| {
                looked.parent() == path.parent()
                    && looked.file_stem() == path.file_name()
                    && os::engine_executable(looked)
            });
            if !known {
                out.seen.push(path);
            }
        }
    };
    for path in places {
        take(path, None, false);
    }
    // The folders Settings' discovery has always looked in.
    for dir in os::executable_dirs(home, env) {
        take(dir.join(name), None, true);
    }
    // Last: an editor's extension replaces its copy at every update.
    for path in extension_programs(home, name) {
        take(path, Some(Source::Extension), false);
    }
    out
}

/// Whether a program found under `name` is the client's own. Antigravity's
/// IDE installs a launcher named `agy` that opens the IDE; it is seen, never
/// taken.
fn is_client(name: &str, path: &Path) -> bool {
    use agent_hud_agents::antigravity::process::{is_command_line, PROGRAM, READ};
    if name != PROGRAM {
        return true;
    }
    // One that can't be read is taken, as before there was a choice.
    let head = read_head(path, READ).unwrap_or_default();
    is_command_line(path, &head, |target| read_head(target, 2))
}

/// A file's first `limit` bytes; None when it can't be read.
fn read_head(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut contents = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut contents))
        .ok()
        .map(|_| contents)
}

/// What a check of the path set in Settings found; None when nothing.
fn manual_problem(name: &str, path: &Path) -> Option<(Problem, String)> {
    let shown = path.display();
    if !path.is_absolute() {
        return Some((
            Problem::NotFullPath,
            format!("{shown} is not a full path. Write the whole path to the program."),
        ));
    }
    let Ok(metadata) = std::fs::metadata(path) else {
        return Some((Problem::Missing, format!("{shown} does not exist.")));
    };
    if metadata.is_dir() {
        return Some((
            Problem::Folder,
            format!("{shown} is a folder. Write the path to the program inside it."),
        ));
    }
    if !os::engine_executable(path) {
        return Some((
            Problem::NotProgram,
            format!("{shown} is not a program this computer can run."),
        ));
    }
    // Only a script under the name is known to be another program: the
    // Antigravity IDE's launcher. A program under another name is not
    // known to be anything, so nothing is said of it here; whether it
    // answers `--version` is asked where versions are.
    if !is_client(name, path) && is_script(path) {
        return Some((
            Problem::OtherProgram,
            format!("{shown} opens the Antigravity IDE. It is not the {name} command line."),
        ));
    }
    None
}

/// Whether a program file is a script: `#!` at its start, or a Windows
/// command file by its name.
pub(super) fn is_script(path: &Path) -> bool {
    let command_file = path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat")
    });
    command_file || read_head(path, 2).is_some_and(|head| head == b"#!")
}

pub(super) fn same_path(a: &Path, b: &Path) -> bool {
    os::same_path(a, b)
}

/// Where a found program came from, by the step that found it: a copy the
/// host lists as carried inside an app, else a folder on `PATH`, else a
/// folder installers are known to use. Nothing is read off the path's text.
pub(super) fn source_of(path: &Path, path_dirs: &[PathBuf], carried: &[PathBuf]) -> Source {
    if carried.iter().any(|copy| same_path(copy, path)) {
        return Source::App;
    }
    let on_path = path
        .parent()
        .is_some_and(|parent| path_dirs.iter().any(|dir| same_path(dir, parent)));
    if on_path {
        Source::Path
    } else {
        Source::Folder
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn programs_cache_invalidates_when_cached_executable_disappears() {
        let temp = tempfile::tempdir().unwrap();
        let bin = temp.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let binary = bin.join(format!("demo-tool{}", std::env::consts::EXE_SUFFIX));
        os::stand_in_executable(&binary).unwrap();
        let mut env = Environment::new();
        env.insert("PATH".into(), bin.to_string_lossy().into_owned());
        clear_cache();

        let first = programs(temp.path(), &env, "demo-tool");
        assert_eq!(first.found.len(), 1);
        assert_eq!(first.found[0].path, binary);

        // Cached hit still returns the found executable.
        let second = programs(temp.path(), &env, "demo-tool");
        assert_eq!(second.found.len(), 1);

        // Removing the binary invalidates the cache immediately on next lookup.
        std::fs::remove_file(&binary).unwrap();
        let after_remove = programs(temp.path(), &env, "demo-tool");
        assert!(after_remove.found.is_empty());
    }
}
