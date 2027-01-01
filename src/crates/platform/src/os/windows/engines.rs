use super::super::{joined_path, path_entries};
use super::shims::{cmd_target, scoop_target, script_host};
use super::{app_support, local_app, variable, Environment};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
    time::{Duration, Instant, SystemTime},
};

const STORE_SCAN_TTL: Duration = Duration::from_secs(30);
const RACY_DIR_WINDOW: Duration = Duration::from_secs(2);

struct StoreAgyCache {
    checked_at: Instant,
    packages_mtime: Option<SystemTime>,
    racy: bool,
    dirs: Vec<PathBuf>,
}

fn store_agy_cache() -> &'static Mutex<HashMap<PathBuf, StoreAgyCache>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, StoreAgyCache>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn forget_store_agy_cache() {
    store_agy_cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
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

fn cached_store_agy_dirs(
    cache: &mut HashMap<PathBuf, StoreAgyCache>,
    local_app_dir: &Path,
) -> Vec<PathBuf> {
    let packages_mtime = std::fs::metadata(local_app_dir.join("Packages"))
        .and_then(|meta| meta.modified())
        .ok();
    let entry = match cache.entry(local_app_dir.to_path_buf()) {
        std::collections::hash_map::Entry::Occupied(entry)
            if !entry.get().racy
                && entry.get().checked_at.elapsed() < STORE_SCAN_TTL
                && entry.get().packages_mtime == packages_mtime =>
        {
            entry.into_mut()
        }
        entry => entry
            .insert_entry(scan_store_agy_candidates(local_app_dir, packages_mtime))
            .into_mut(),
    };
    // An existing package can gain a CLI without changing Packages' mtime.
    entry
        .dirs
        .iter()
        .filter(|dir| dir.is_dir())
        .cloned()
        .collect()
}

fn scan_store_agy_candidates(
    local_app_dir: &Path,
    packages_mtime: Option<SystemTime>,
) -> StoreAgyCache {
    StoreAgyCache {
        checked_at: Instant::now(),
        packages_mtime,
        racy: is_racy_mtime(packages_mtime),
        dirs: find_store_packages(local_app_dir, "")
            .into_iter()
            .map(|package| package.join("LocalCache/Local/agy/bin"))
            .collect(),
    }
}

fn program_files(env: &Environment) -> PathBuf {
    variable(env, "ProgramFiles").unwrap_or_else(|| PathBuf::from("C:/Program Files"))
}

pub(super) fn find_store_packages(local_app_dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut store: Vec<PathBuf> = std::fs::read_dir(local_app_dir.join("Packages"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(prefix))
        })
        .map(|entry| entry.path())
        .collect();
    store.sort();
    store
}

/// Where the Claude desktop app keeps its data (sign-in, session metadata,
/// its own command line): roaming AppData, the Microsoft Store package's
/// redirected copy of it (`Packages\Claude_<publisher>\LocalCache\Roaming\Claude`),
/// and `%LOCALAPPDATA%\Claude-Data`, which the MSIX package keeps out of that
/// redirection, at most one folder down (`Claude-Data\claude_<publisher>`;
/// agent-hud-open#74). Only folders that exist.
pub(crate) fn claude_desktop_bases(home: &Path, env: &Environment) -> Vec<PathBuf> {
    let mut bases = vec![app_support(home, env).join("Claude")];
    bases.extend(
        find_store_packages(&local_app(home, env), "Claude_")
            .into_iter()
            .map(|package| package.join("LocalCache/Roaming/Claude")),
    );
    let moved = local_app(home, env).join("Claude-Data");
    let mut profiles: Vec<PathBuf> = std::fs::read_dir(&moved)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    profiles.sort();
    bases.extend(profiles);
    bases.push(moved);
    bases.retain(|base| base.is_dir());
    bases
}

pub(crate) fn application_installed(home: &Path, env: &Environment, name: &str) -> bool {
    if matches!(name, "Codex" | "ChatGPT") {
        return super::codex::installation(home, env).installed;
    }
    if name == "Claude"
        && (super::registered_bundle("com.anthropic.claudefordesktop")
            || local_app(home, env).join("AnthropicClaude").is_dir()
            || !find_store_packages(&local_app(home, env), "Claude_").is_empty())
    {
        return true;
    }
    application_places(home, env, name)
        .iter()
        .any(|folder| folder.is_dir())
}

/// Where an app of this name is looked for: its install folder.
pub(crate) fn application_places(home: &Path, env: &Environment, name: &str) -> Vec<PathBuf> {
    let mut roots = vec![local_app(home, env).join("Programs"), program_files(env)];
    if let Some(x86) = variable(env, "ProgramFiles(x86)") {
        roots.push(x86);
    }
    roots.into_iter().map(|dir| dir.join(name)).collect()
}

/// A program of the app registered under this identifier.
pub(crate) fn bundle_path(id: &str) -> Option<PathBuf> {
    let home = super::home_dir().ok()?;
    super::apps::desktop_for(&home, id).into_iter().next()
}

fn antigravity_cli_dirs(home: &Path, env: &Environment, include_store: bool) -> Vec<PathBuf> {
    let roots = [
        local_app(home, env).join("Programs/antigravity"),
        program_files(env).join("Antigravity"),
    ];
    // The CLI's own installer (antigravity.google/cli/install.ps1), then the
    // desktop apps.
    let mut dirs = vec![local_app(home, env).join("agy/bin")];
    if include_store {
        // The same installer run from inside a packaged app, as when the Codex
        // or Claude app from the Store is asked to install agy: Windows sends
        // what such an app writes under AppData to the package's own copy
        // (`Packages\<package>\LocalCache\Local`), while the app itself reports
        // the usual `AppData\Local\agy\bin`.
        let mut cache = store_agy_cache()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        dirs.extend(cached_store_agy_dirs(&mut cache, &local_app(home, env)));
    }
    for root in roots {
        dirs.push(root.join("bin"));
        dirs.push(root.join("resources/app/bin"));
        dirs.push(root.join("resources/bin"));
    }
    dirs
}

pub(super) fn dedup_paths(paths: &mut Vec<PathBuf>) {
    let mut seen = HashSet::new();
    paths.retain(|path| {
        let key = path.to_string_lossy().to_ascii_lowercase();
        seen.insert(key)
    });
}

fn executable_dirs_with_store_agy(
    home: &Path,
    env: &Environment,
    include_store_agy: bool,
) -> Vec<PathBuf> {
    let mut dirs = path_entries(env);
    dirs.extend([
        home.join(".local/bin"),
        home.join(".bun/bin"),
        home.join(".npm-global/bin"),
        home.join(".kimi-code/bin"),
        home.join(".zcode/bin"),
        home.join(".antigravity/antigravity/bin"),
        home.join("scoop/shims"),
        app_support(home, env).join("npm"),
        local_app(home, env).join("pnpm"),
        local_app(home, env).join("Microsoft/WinGet/Links"),
    ]);
    if let Some(pnpm) = variable(env, "PNPM_HOME") {
        dirs.push(pnpm);
    }
    if let Some(nvm) = variable(env, "NVM_SYMLINK") {
        dirs.push(nvm);
    }
    if let Some(volta) = variable(env, "VOLTA_HOME") {
        dirs.push(volta.join("bin"));
    } else {
        dirs.push(local_app(home, env).join("Volta/bin"));
    }
    if let Some(fnm) = variable(env, "FNM_MULTISHELL_PATH") {
        dirs.push(fnm);
    }
    dirs.extend(antigravity_cli_dirs(home, env, include_store_agy));
    dedup_paths(&mut dirs);
    dirs
}

pub(crate) fn executable_dirs(home: &Path, env: &Environment) -> Vec<PathBuf> {
    executable_dirs_with_store_agy(home, env, false)
}

pub(crate) fn discovered_executable(path: &Path) -> bool {
    ["exe", "cmd", "bat", "ps1"]
        .iter()
        .any(|extension| path.with_extension(extension).is_file())
        || path.is_file()
}

pub(crate) fn engine_executable(path: &Path) -> bool {
    path.is_file()
        && path.extension().is_some_and(|extension| {
            extension.to_str().is_some_and(|extension| {
                ["exe", "cmd", "bat"]
                    .iter()
                    .any(|allowed| extension.eq_ignore_ascii_case(allowed))
            })
        })
}

fn claude_local_versions(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();
        let candidate = if path.is_dir() {
            path.join("claude.exe")
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            path
        } else {
            continue;
        };
        if candidate.is_file() {
            let modified = std::fs::metadata(&candidate)
                .and_then(|meta| meta.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            found.push((modified, candidate));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    found.into_iter().map(|(_, path)| path).collect()
}

#[cfg(test)]
pub(crate) fn engine_candidates(home: &Path, env: &Environment, name: &str) -> Vec<PathBuf> {
    engine_places(home, env, name).0
}

/// Where a client's command line may be, in the order taken, and which of
/// those are copies an app carries inside itself: known here, where each is
/// listed, not read off the path.
pub(crate) fn engine_places(
    home: &Path,
    env: &Environment,
    name: &str,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    if name == "workbuddy-app" {
        // Only WorkBuddy's own install, never whatever else carries the name.
        let pf86 =
            variable(env, "ProgramFiles(x86)").unwrap_or_else(|| "C:/Program Files (x86)".into());
        let app = vec![
            local_app(home, env).join("Programs/WorkBuddy/WorkBuddy.exe"),
            program_files(env).join("WorkBuddy/WorkBuddy.exe"),
            pf86.join("WorkBuddy/WorkBuddy.exe"),
        ];
        return (app.clone(), app);
    }
    let mut paths = if name == "codex" {
        super::codex::installation(home, env).engines
    } else {
        Vec::new()
    };
    let mut carried = paths.clone();
    let mut dirs = vec![
        home.join(".local/bin"),
        home.join(".bun/bin"),
        home.join(".claude/local"),
    ];
    dirs.extend(executable_dirs_with_store_agy(
        home,
        env,
        name == agent_hud_agents::antigravity::process::PROGRAM,
    ));
    dedup_paths(&mut dirs);

    for dir in &dirs {
        paths.push(dir.join(format!("{name}.exe")));
        if name == "claude" {
            paths.push(dir.join("node_modules/@anthropic-ai/claude-code/bin/claude.exe"));
        }
        for ext in ["cmd", "bat"] {
            let shim = dir.join(format!("{name}.{ext}"));
            if let Some(target) = cmd_target(&shim, env) {
                paths.push(target);
            }
        }
        if let Some(target) = scoop_target(&dir.join(format!("{name}.shim"))) {
            paths.push(target);
        }
    }

    match name {
        "claude" => {
            paths.extend(claude_local_versions(
                &home.join(".local/share/claude/versions"),
            ));
            let app = super::claude::engines(home, env);
            carried.extend(app.iter().cloned());
            paths.extend(app);
        }
        "codex" => paths.push(home.join(".codex/.sandbox-bin/codex.exe")),
        // OpenCode's install script's folder, then the copy its desktop app
        // carries (installed for the user under `Programs\OpenCode`).
        "opencode" => {
            paths.push(home.join(".opencode/bin/opencode.exe"));
            let app = local_app(home, env).join("Programs/OpenCode/resources/opencode-cli.exe");
            carried.push(app.clone());
            paths.push(app);
        }
        // MiniMax Code's installer puts its launcher in `.minimax-code` and
        // adds that folder to the user's Path: an app already running, or one
        // started with `MCODE_NO_MODIFY_PATH`, still finds it there.
        "mcode" => paths.push(home.join(".minimax-code/mcode.cmd")),
        _ => {}
    }

    for dir in &dirs {
        paths.push(dir.join(format!("{name}.cmd")));
        paths.push(dir.join(format!("{name}.bat")));
    }

    // A script host is never the client itself, whichever way it was found.
    paths.retain(|path| !script_host(path));
    dedup_paths(&mut paths);
    (paths, carried)
}

pub(crate) fn engine_path(home: &Path, env: &Environment) -> String {
    joined_path(executable_dirs_with_store_agy(home, env, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::windows::fs::OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
    };

    #[test]
    fn a_stable_store_cache_hit_checks_for_bin_inside_an_existing_package() {
        let temp = tempfile::tempdir().unwrap();
        let local_app = temp.path();
        let packages = local_app.join("Packages");
        let package = packages.join("OpenAI.Codex_2p2nqsd0c76g0");
        fs::create_dir_all(&package).unwrap();
        fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&packages)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();

        let mut cache = HashMap::new();
        assert!(cached_store_agy_dirs(&mut cache, local_app).is_empty());
        let entry = &cache[local_app];
        assert!(!entry.racy);
        let (checked_at, packages_mtime) = (entry.checked_at, entry.packages_mtime);

        let bin = package.join("LocalCache/Local/agy/bin");
        fs::create_dir_all(&bin).unwrap();
        assert_eq!(cached_store_agy_dirs(&mut cache, local_app), [bin]);
        assert_eq!(cache[local_app].packages_mtime, packages_mtime);
        assert_eq!(cache[local_app].checked_at, checked_at);
    }
}
