//! Compile-time host boundary. Provider schemas and account/usage decisions stay
//! in the shared adapters; only paths, native application lookup and OS commands
//! are selected here. A successful portable read is data, not a cross-OS QA claim.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
pub(crate) type Environment = HashMap<String, String>;

/// What the person's shell sets, read once at launch and on "Check again"
/// (`installs::refresh`): the folders on its `PATH`, and its other variables
/// where the host's shell has start-up files of its own (none on Windows,
/// whose programs take the registry's environment).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShellReading {
    pub path: Vec<PathBuf>,
    pub variables: std::collections::BTreeMap<String, String>,
}
#[cfg(target_os = "macos")]
#[path = "macos/mod.rs"]
mod target;
#[cfg(target_os = "windows")]
#[path = "windows/mod.rs"]
mod target;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod target;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
compile_error!("agent-hud-platform supports macOS, Windows and Linux host builds only");
#[cfg(unix)]
mod unix;
#[cfg(target_os = "macos")]
pub use target::registered_applications;
pub(crate) use target::*;
#[cfg(not(target_os = "macos"))]
pub(crate) use writer_locks::codex_writer_lookup;
#[cfg(not(target_os = "macos"))]
mod writer_locks {
    use super::{file_holder, Path};

    pub(crate) fn codex_writer_lookup(folder: &Path) -> impl Fn(&str) -> Option<String> + '_ {
        move |id| file_holder(&folder.join(format!("{id}.lock")))
    }
}
#[cfg(unix)]
pub(crate) use unix::incompatible_engine;

#[cfg(unix)]
pub(crate) mod program_cache {
    use super::{Environment, Path};
    use crate::installs::Programs;
    pub(crate) fn forget() {}
    #[derive(Default)]
    pub(crate) struct Checks {}
    pub(crate) fn get_or_lookup(
        _: &mut Checks,
        _: &Path,
        _: &Environment,
        _: &str,
        lookup: impl FnOnce() -> Programs,
    ) -> Programs {
        lookup()
    }
}
#[cfg(not(target_os = "macos"))]
pub(crate) mod gemini {
    use crate::delivery::Failure;
    use serde_json::Value;
    use std::sync::{Arc, RwLock, Weak};

    const UNSUPPORTED: &str = "Gemini Desktop requires macOS";
    pub fn install_gemini(
        _: Weak<RwLock<Option<Arc<Value>>>>,
        _: agent_hud_core::conversation_feed::Sink,
    ) {
    }
    pub fn gemini_chat(_: &Value, _: &Value) -> Result<Value, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn gemini_task_origin(_: &str, _: &str) -> Result<String, String> {
        Err(UNSUPPORTED.into())
    }
    pub(crate) fn available(_: Option<&str>) -> bool {
        false
    }
    pub(crate) fn bound(_: &str, _: &str) -> bool {
        false
    }
    pub(crate) fn submit(
        _: Option<&str>,
        _: &str,
        _: Option<&str>,
    ) -> Result<(String, String), Failure> {
        Err(Failure::Unsupported(UNSUPPORTED.into()))
    }
    pub(crate) mod embedded {
        pub(crate) fn current() -> Option<String> {
            None
        }
        pub(crate) fn send(_: &str, _: &str) -> Result<(), super::Failure> {
            Err(super::Failure::Unsupported(super::UNSUPPORTED.into()))
        }
    }
    pub fn gemini_accessibility(_: bool) -> bool {
        false
    }

    #[derive(Default)]
    pub struct GeminiTasks;

    impl GeminiTasks {
        pub fn look(&mut self, _: bool) -> Option<bool> {
            None
        }
    }

    pub(crate) fn usage(_: bool) -> Result<serde_json::Value, String> {
        Err("Gemini Desktop usage is available only on macOS".into())
    }
}

#[cfg(target_os = "windows")]
pub(crate) use target::{bring_window_forward, is_main_window};
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
pub(crate) use unix::stand_in_launcher;

/// A folder that only passes short-lived words between the app and a
/// client's plugin or hooks. One another account made, as an elevated run or
/// a copied data folder leaves behind, is set aside under a new name and made
/// again: the app never takes over what another account owns, and nothing in
/// such a folder outlives a minute.
pub(crate) fn channel_directory(path: &Path) -> Result<(), String> {
    let Err(error) = private_directory(path) else {
        return Ok(());
    };
    let foreign = std::fs::symlink_metadata(path).is_ok_and(|metadata| {
        metadata.is_dir() && !metadata.is_symlink() && !owned_by_user(path, &metadata)
    });
    if !foreign {
        return Err(error);
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let aside = path.with_file_name(format!("{name}.other-owner-{at}"));
    std::fs::rename(path, &aside).map_err(|_| {
        format!(
            "{} belongs to another account and could not be moved aside. Give it to this user or delete it, then start Agent HUD again.",
            path.display()
        )
    })?;
    private_directory(path)
}

/// The outermost application bundle a path lies in: `/Applications/Trae.app`
/// for its main program and for a helper inside its `Frameworks` alike.
pub(crate) fn outer_bundle(path: &Path) -> Option<PathBuf> {
    let mut bundle = PathBuf::new();
    for part in path.components() {
        bundle.push(part);
        if part.as_os_str().to_string_lossy().ends_with(".app") {
            return Some(bundle);
        }
    }
    None
}

/// The directory a client's variable moves its files to: the value without
/// the whitespace around it, used as written, as the clients themselves read
/// it (agent-hud-native-open ClientHome.variable); None when unset, empty or only
/// whitespace.
pub(crate) fn variable(env: &Environment, key: &str) -> Option<PathBuf> {
    environment_value(env, key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}
/// A client's own command line (`claude`, `codex`, `agy`), where it is found
/// on this host: an app's bundled copy as well as one on PATH.
pub(crate) fn find_engine(home: &Path, env: &Environment, name: &str) -> Option<PathBuf> {
    find_engines(home, env, name).into_iter().next()
}
/// A client's command line found earlier while it is still there, else
/// looked for again: an update can move it while the app runs, as the
/// Codex inside a Windows Store package, whose folder names the version
/// (agent-hud-open#231).
pub(crate) fn follow_engine(
    found: Option<&Path>,
    look: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    match found {
        Some(found) if engine_executable(found) => Some(found.to_path_buf()),
        _ => look(),
    }
}
/// Every copy of a client's command line [`find_engine`] could take, in the
/// order it would: for a check that the first one may fail, as when the
/// desktop IDE's launcher of the same name comes before the CLI.
///
/// The answer is the install record's (`installs::programs`): the path
/// written in Settings first, then this host's places, then the copies
/// editors' extensions carry.
pub(crate) fn find_engines(home: &Path, env: &Environment, name: &str) -> Vec<PathBuf> {
    crate::installs::programs(home, env, name).paths()
}
/// A base folder of the agents' locations on this host.
pub(crate) fn folder(home: &Path, env: &Environment, base: agent_hud_agents::Base) -> PathBuf {
    match base {
        agent_hud_agents::Base::Home => home.to_path_buf(),
        agent_hud_agents::Base::AppData => app_support(home, env),
        agent_hud_agents::Base::DataHome => data_home(home, env),
        agent_hud_agents::Base::ConfigHome => config_home(home, env),
    }
}
/// The file system, for resolving the agents' locations.
pub(crate) struct Disk;
impl agent_hud_agents::Places for Disk {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn same(&self, a: &Path, b: &Path) -> bool {
        a.canonicalize()
            .ok()
            .zip(b.canonicalize().ok())
            .is_some_and(|(a, b)| a == b)
    }
    fn names(&self, folder: &Path) -> Vec<String> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .collect()
    }
}
/// Every path `location` names on this host.
pub(crate) fn resolve(
    home: &Path,
    env: &Environment,
    location: &agent_hud_agents::Location,
) -> Vec<PathBuf> {
    location.resolve(
        &folder(home, env, location.base),
        &|key| environment_value(env, key).map(str::to_owned),
        &Disk,
    )
}
/// Where the engine reads sessions on this host: every agent's sources, in
/// the agents' order, each path once.
pub(crate) fn agent_source_roots(
    home: &Path,
    env: &Environment,
) -> Vec<agent_hud_core::SourceRoot> {
    let mut roots: Vec<agent_hud_core::SourceRoot> = Vec::new();
    for agent in agent_hud_agents::ALL {
        for source in agent.sources.on(OS).value().copied().unwrap_or_default() {
            for path in resolve(home, env, &source.location) {
                if !roots
                    .iter()
                    .any(|root| root.path == path && root.provider == source.reads_as)
                {
                    roots.push(agent_hud_core::SourceRoot {
                        path,
                        provider: source.reads_as,
                    });
                }
            }
        }
    }
    roots
}
pub(crate) fn config_home(home: &Path, env: &Environment) -> PathBuf {
    variable(env, "XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"))
}
pub(crate) fn data_home(home: &Path, env: &Environment) -> PathBuf {
    variable(env, "XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"))
}
pub(crate) fn path_entries(env: &Environment) -> Vec<PathBuf> {
    environment_value(env, "PATH")
        .map(std::env::split_paths)
        .into_iter()
        .flatten()
        .collect()
}
pub(crate) fn joined_path(paths: Vec<PathBuf>) -> String {
    std::env::join_paths(paths)
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
/// This host's processes, as Claude Code's process registry asks after them.
pub(crate) struct HostPids;
impl agent_hud_agents::claude::processes::Pids for HostPids {
    fn os(&self) -> agent_hud_agents::Os {
        OS
    }
    fn runs(&self, pid: i32, started: Option<i64>) -> bool {
        process_runs(pid, started)
    }
}
/// A parent process of this one, as the kernel reports it.
pub(crate) struct ProcessAncestor {
    /// None where the host does not report it.
    pub pid: Option<u32>,
    pub executable: PathBuf,
    pub arguments: Vec<String>,
    /// The application bundle identifier, on hosts that have bundles.
    pub bundle: Option<String>,
}
#[derive(Clone)]
pub(crate) struct ProcessInfo {
    pub pid: u32,
    pub executable: String,
    pub command: String,
    /// A verified same-user parent image, when the host can determine it.
    pub parent_executable: Option<String>,
}

pub(crate) fn capabilities() -> serde_json::Value {
    serde_json::json!({"os":std::env::consts::OS,"validation":VALIDATION,"clientDiscovery":"implemented","portableAccountReaders":{"claude":PORTABLE_VALIDATION,"codex":PORTABLE_VALIDATION,"cursor":PORTABLE_VALIDATION,"deepseek":PORTABLE_VALIDATION},"antigravityLocalService":agent_hud_agents::antigravity::LOCAL_SERVICE.support.on(OS).label(),"legacyMacHistory":LEGACY_MAC_HISTORY,"scripts":"build-time-embedded"})
}

/// Where the engine reads sessions: the agents' sources on this host. Each
/// host selects this explicitly; WSL, Store and client-container roots need
/// adapters of their own.
pub(super) fn portable_cli_roots(home: &Path) -> Vec<agent_hud_core::SourceRoot> {
    agent_source_roots(home, &std::env::vars().collect::<Environment>())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command line found earlier is kept while it is there; once an update
    /// took it away, or none was found, it is looked for again (#231).
    #[test]
    fn a_command_line_gone_since_launch_is_looked_for_again() {
        let here = std::env::current_exe().unwrap();
        let now = std::env::temp_dir().join("codex-now");
        assert_eq!(
            follow_engine(Some(&here), || Some(now.clone())),
            Some(here.clone())
        );
        let gone = here.with_file_name("gone-since-the-update");
        assert_eq!(
            follow_engine(Some(&gone), || Some(now.clone())),
            Some(now.clone())
        );
        assert_eq!(follow_engine(None, || Some(now.clone())), Some(now));
        assert_eq!(follow_engine(Some(&gone), || None), None);
    }

    /// The sources every agent's descriptor names, under a home without
    /// variables set (Grok Bot's cache is left out: only macOS has it;
    /// Cursor's, Goose's, Alma's and the editors' places differ by OS and
    /// are checked after).
    #[test]
    fn roots_follow_the_descriptors() {
        let temp = tempfile::tempdir().unwrap();
        let home = &temp.path().join("home");
        let all = agent_source_roots(home, &Environment::new());
        let app_data = app_support(home, &Environment::new());
        let gemini = all
            .iter()
            .filter(|root| root.provider == "gemini")
            .map(|root| root.path.clone())
            .collect::<Vec<_>>();
        let expected = if OS == agent_hud_agents::Os::MacOs {
            vec![home.join("Library/Caches/com.google.GeminiMacOS/Gemini")]
        } else {
            vec![]
        };
        assert_eq!(gemini, expected);
        let in_editor = |root: &agent_hud_core::SourceRoot| {
            matches!(root.provider, "cline" | "roo-code") && root.path.starts_with(&app_data)
        };
        let roots = all
            .iter()
            .filter(|root| {
                !matches!(
                    root.provider,
                    "grok-bot" | "cursor" | "goose" | "alma" | "gemini"
                )
            })
            .filter(|root| !in_editor(root))
            .map(|root| {
                let path = root.path.strip_prefix(home).unwrap().to_owned();
                (root.provider, path)
            })
            .collect::<Vec<_>>();
        // Cursor: its database under the application data folder, then,
        // where its hooks run, the turn log in Agent HUD's data folder.
        let cursor = all
            .iter()
            .filter(|root| root.provider == "cursor")
            .map(|root| root.path.clone())
            .collect::<Vec<_>>();
        assert!(cursor[0].ends_with("Cursor/User/globalStorage/state.vscdb"));
        assert!(cursor.len() <= 2);
        assert!(cursor[1..]
            .iter()
            .all(|path| path.ends_with(Path::new(target::DATA_FOLDER).join("clients/cursor"))));
        let expected = [
            ("claude", ".claude/projects"),
            ("claude", ".config/claude/projects"),
            ("codex-index", ".codex/session_index.jsonl"),
            ("codex", ".codex/sessions"),
            ("codex", ".codex/archived_sessions"),
            ("deepseek", ".dsh/sessions"),
            ("antigravity", ".gemini/antigravity-cli"),
            ("antigravity", ".gemini/antigravity-cli/conversations"),
            ("antigravity", ".gemini/antigravity-agent-hud"),
            ("antigravity", ".gemini/antigravity-agent-hud/conversations"),
            ("antigravity", ".gemini/antigravity"),
            ("antigravity", ".gemini/antigravity/conversations"),
            ("antigravity", ".gemini/antigravity-ide"),
            ("grok-cli", ".grok/sessions"),
            ("grok-cli", ".grok/logs"),
            ("copilot", ".copilot/session-state"),
            ("copilot", ".copilot/otel"),
            ("copilot", ".copilot/session-store.db"),
            ("openclaw", ".clawdbot/agents"),
            ("hermes", ".hermes"),
            ("zcode", ".zcode/cli/db"),
            ("codebuddy", ".codebuddy/projects"),
            ("workbuddy", ".workbuddy/projects"),
            ("workbuddy", ".workbuddy-ai/projects"),
            ("qwen", ".qwen/projects"),
            ("opencode", ".local/share/opencode"),
            ("opencode", ".local/share/opencode/storage/message"),
            ("kimi", ".kimi-code/sessions"),
            ("kimi", ".kimi/sessions"),
            ("pi", ".pi/agent/sessions"),
            ("qoder", ".qoder/projects"),
            ("qoder", "<app>/Qoder/SharedClientCache/cli/projects"),
            ("qoder", ".qoder/logs/sessions"),
            ("qoder-cn", ".qoder-cn/projects"),
            (
                "qoder-cn",
                "<app>/QoderCN/SharedClientCache/cache/db/local.db",
            ),
            ("qoder-work", ".qoderwork/projects"),
            ("devin", ".local/share/devin/cli"),
            ("minimax-code", ".minimax/v2/sqlite/runtime-state.sqlite"),
            ("kilo", ".local/share/kilo"),
            ("mimocode", ".local/share/mimocode"),
            ("teleagent", ".local/share/TeleAgent"),
            ("omp", ".omp/agent/sessions"),
            ("droid", ".factory/sessions"),
            ("cline", ".cline/data/sessions"),
            ("cline", ".cline/data/tasks"),
        ];
        // The application data folder differs by OS.
        let app = folder(home, &Environment::new(), agent_hud_agents::Base::AppData);
        let app = app.strip_prefix(home).unwrap();
        let expected = expected
            .iter()
            .map(|(provider, path)| match path.strip_prefix("<app>/") {
                Some(rest) => (*provider, app.join(rest)),
                None => (*provider, PathBuf::from(path)),
            })
            .collect::<Vec<_>>();
        assert_eq!(roots, expected);

        // Cline's and Roo Code's tasks in each editor's application data.
        let editors = |provider: &str, extension: &str| {
            let found = all
                .iter()
                .filter(|root| root.provider == provider && in_editor(root))
                .map(|root| root.path.clone())
                .collect::<Vec<_>>();
            assert_eq!(found.len(), 7, "{provider}");
            assert_eq!(
                found[0],
                app_data
                    .join("Code/User/globalStorage")
                    .join(extension)
                    .join("tasks")
            );
        };
        editors("cline", "saoudrizwan.claude-dev");
        editors("roo-code", "rooveterinaryinc.roo-cline");
        // Goose: the XDG data folder, or the roaming AppData folder on Windows.
        let goose = all
            .iter()
            .filter(|root| root.provider == "goose")
            .map(|root| root.path.clone())
            .collect::<Vec<_>>();
        let expected = if OS == agent_hud_agents::Os::Windows {
            app_data.join("Block/goose/data/sessions")
        } else {
            home.join(".local/share/goose/sessions")
        };
        assert_eq!(goose, [expected]);
        // Alma: its database in the application data folder, where it ships.
        let alma = all
            .iter()
            .filter(|root| root.provider == "alma")
            .map(|root| root.path.clone())
            .collect::<Vec<_>>();
        let expected = match OS {
            agent_hud_agents::Os::Linux => vec![],
            _ => vec![app_data.join("Alma/chat_threads.db")],
        };
        assert_eq!(alma, expected);
    }

    #[test]
    fn capabilities_reports_antigravity_local_service_available() {
        let label = capabilities()["antigravityLocalService"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            matches!(label.as_str(), "live-verified" | "unverified"),
            "unexpected antigravityLocalService label: {label}"
        );
    }
}

#[cfg(test)]
mod bundle_tests {
    use super::outer_bundle;

    #[test]
    fn a_helper_and_its_app_share_the_outermost_bundle() {
        // Absolute on every OS; nothing here is created.
        let root = std::env::temp_dir().join("agent-hud-bundles");
        let trae = root.join("Applications/Trae.app");
        assert_eq!(
            outer_bundle(&trae.join("Contents/MacOS/Electron")),
            Some(trae.clone())
        );
        assert_eq!(
            outer_bundle(&trae.join(
                "Contents/Frameworks/Trae Helper (Plugin).app/Contents/MacOS/Trae Helper (Plugin)"
            )),
            Some(trae)
        );
        assert_eq!(outer_bundle(&root.join("me/.kimi-code/bin/kimi")), None);
    }
}

/// Programs that only start another, passed over when a process is named by
/// what runs it: a Codex in a shell in a terminal is named by the terminal.
pub(crate) fn only_starts_others(executable: &Path) -> bool {
    let stem = executable
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let stem = stem.split('-').next().unwrap_or_default();
    matches!(
        stem,
        "codex"
            | "node"
            | "bun"
            | "sh"
            | "bash"
            | "zsh"
            | "fish"
            | "dash"
            | "env"
            | "sudo"
            | "login"
            | "cmd"
            | "powershell"
            | "pwsh"
            | "conhost"
            | "openconsole"
            | "tmux"
            | "screen"
    )
}

/// The name a holder takes when this app itself started it.
pub(crate) const OURS: &str = "Agent HUD";

/// Processes of the system itself, which start programs for everyone: a
/// walk up from a program ends at one, never naming it (a Codex started
/// from Explorer or a scheduled task, or Codex's own background server,
/// whose parent is launchd, systemd or init).
pub(crate) fn system_process(executable: &Path) -> bool {
    let stem = executable
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        stem.as_str(),
        "launchd"
            | "systemd"
            | "init"
            | "sshd"
            | "explorer"
            | "svchost"
            | "services"
            | "taskhostw"
            | "wininit"
            | "winlogon"
            | "runtimebroker"
            | "sihost"
    )
}

/// The name of a process holding a file, walking up from it (`parent` gives
/// a process's parent and its program): the outermost application bundle
/// it or a parent lies in where `bundles`, else the first program that does
/// more than start another, before a process of the system. A Codex with no
/// such program above it (its background server, one started from
/// Explorer) is named Codex.
pub(crate) fn holder_name(
    holder: u32,
    bundles: bool,
    mut parent: impl FnMut(u32) -> Option<(u32, PathBuf)>,
) -> Option<String> {
    let mut current = holder;
    let mut seen = std::collections::HashSet::new();
    let mut codex = false;
    let own = std::process::id();
    while current > 1 && seen.len() < 16 && seen.insert(current) {
        // A Codex this app started (`codex exec resume`) is its own.
        if current == own {
            return Some(OURS.to_owned());
        }
        let Some((up, executable)) = parent(current) else {
            break;
        };
        if bundles {
            if let Some(bundle) = outer_bundle(&executable) {
                return bundle
                    .file_stem()
                    .map(|name| name.to_string_lossy().into_owned());
            }
        }
        if system_process(&executable) {
            break;
        }
        let stem = executable
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !only_starts_others(&executable) {
            return Some(stem);
        }
        codex |= stem.to_ascii_lowercase().starts_with("codex");
        current = up;
    }
    codex.then(|| "Codex".to_owned())
}

#[cfg(test)]
mod holder_names {
    use super::holder_name;
    use std::path::PathBuf;

    /// Names the holder of a chain of processes, nearest first; the last
    /// one's parent is 1.
    fn named(chain: &[&str], bundles: bool) -> Option<String> {
        // A container can assign the test runner PID 10. No fake process
        // should then be recognized as the running Agent HUD.
        let first = std::process::id() + 1;
        holder_name(first, bundles, |pid| {
            let at = (pid - first) as usize;
            let up = if at + 1 < chain.len() { pid + 1 } else { 1 };
            chain.get(at).map(|path| (up, PathBuf::from(path)))
        })
    }

    #[test]
    fn the_program_a_codex_runs_in_is_named() {
        let app = [
            "/Applications/ChatGPT.app/Contents/Resources/codex",
            "/sbin/launchd",
        ];
        assert_eq!(named(&app, true).as_deref(), Some("ChatGPT"));
        let iterm = [
            "/opt/homebrew/bin/codex",
            "/bin/zsh",
            "/usr/bin/login",
            "/Applications/iTerm.app/Contents/MacOS/iTerm2",
        ];
        assert_eq!(named(&iterm, true).as_deref(), Some("iTerm"));
        let windows_app = ["C:/x/app/resources/codex.exe", "C:/x/app/ChatGPT.exe"];
        assert_eq!(named(&windows_app, false).as_deref(), Some("ChatGPT"));
        let terminal = ["codex.exe", "pwsh.exe", "WindowsTerminal.exe"];
        assert_eq!(named(&terminal, false).as_deref(), Some("WindowsTerminal"));
    }

    /// Codex's background server, a Codex in tmux, or one Explorer or a
    /// scheduled task started has no program of its own above it.
    #[test]
    fn a_codex_with_only_the_system_above_it_is_named_codex() {
        for chain in [
            &[
                "/home/t/.codex/packages/x/bin/codex",
                "/home/t/bin/codex",
                "/sbin/init",
            ][..],
            &[
                "/usr/bin/codex",
                "/usr/bin/bash",
                "/usr/bin/tmux",
                "/usr/lib/systemd/systemd",
            ],
            &["codex.exe", "cmd.exe", "explorer.exe"],
            &["codex.exe", "svchost.exe", "services.exe"],
            &[
                "/opt/homebrew/bin/codex",
                "/opt/homebrew/bin/codex",
                "/sbin/launchd",
            ],
        ] {
            assert_eq!(named(chain, true).as_deref(), Some("Codex"), "{chain:?}");
        }
        assert_eq!(
            named(&["/usr/bin/other", "/sbin/init"], false).as_deref(),
            Some("other")
        );
        assert_eq!(named(&["/usr/bin/bash", "/sbin/init"], false), None);
    }
}

#[cfg(test)]
mod holder_probe {
    /// By hand, on each system, with a Codex thread open in an app:
    /// `AGENT_HUD_HELD_LOCK=<codex home>/thread-writer-locks/<thread>.lock
    /// cargo test -p agent-hud-platform names_the_app_of_a_held_lock -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn names_the_app_of_a_held_lock() {
        let path = std::env::var("AGENT_HUD_HELD_LOCK").unwrap();
        eprintln!(
            "holder: {:?}",
            super::file_holder(std::path::Path::new(&path))
        );
    }
}
