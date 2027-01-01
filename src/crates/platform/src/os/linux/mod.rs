pub(crate) use super::unix::folders::{is_reparse_point, link_folder, other_volume};
#[cfg(any(test, feature = "fixtures"))]
pub(crate) use super::unix::stand_in_executable;
pub(crate) use super::unix::{
    engine_command, environment_value, hook_configuration, hook_text, is_shell, owned_by_user,
    owner_only, private_append, private_directory, private_file, read_stdin, small_file,
    user_transcript,
};
use super::{config_home, data_home, joined_path, path_entries, Environment, ProcessInfo};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
mod git;
pub(crate) use git::git_command;
mod apps;
mod holder;
mod process;
pub(crate) use super::unix::ending::{end_process, settle_terminal, ENDS_PROCESSES};
pub(crate) use holder::{file_holder, file_holder_pid};
mod secrets;
pub(crate) use apps::{activate_app, app_running, launch_app, ACTIVATES_APPS};
pub(crate) use process::{
    codex_cli_on_port, parent_processes, process_runs, process_stamp, process_start, terminal_io,
    terminal_of,
};
/// No application bundles here: an MCP call is matched by its own parent.
pub(crate) fn app_ancestors(_pid: u32) -> Vec<u32> {
    Vec::new()
}
pub(crate) use secrets::{app_cookie, app_secret, stored_secret, unseal_safe_storage};
pub(crate) const READS_PROCESS_ENVIRONMENT: bool = false;
/// Claude has no desktop app on this host to take a background job in.
pub(crate) const MOVES_CLAUDE_JOBS: bool = false;
/// Claude has no desktop app on this host to open a Project thread in.
pub(crate) const OPENS_CLAUDE_PROJECTS: bool = false;
/// `text` as this file system compares folder names: plain text, with no
/// trailing separator, and letter case kept (a case-sensitive volume keeps
/// two folders apart that differ in case only).
pub(crate) fn comparable_folder(text: &str) -> String {
    text.trim_end_matches('/').to_owned()
}
pub(crate) const VALIDATION: &str = "unverified";
pub(crate) const PORTABLE_VALIDATION: &str = "unverified";
/// The operating system whose facts the agents' descriptors give here.
pub(crate) const OS: agent_hud_agents::Os = agent_hud_agents::Os::Linux;
pub(crate) const LEGACY_MAC_HISTORY: bool = false;
// Linux packages supply their own launcher, which must be stable even through symlinks.
pub(crate) const INTEGRATIONS_FOLLOW_EXECUTABLE: bool = false;
pub(crate) fn hook_program_available(path: &Path) -> bool {
    let transient = |path: &Path| {
        let text = path.to_string_lossy();
        text.starts_with("/Volumes/")
            || text.contains("/AppTranslocation/")
            || path.components().any(|part| part.as_os_str() == "target")
    };
    path.is_file() && !transient(path) && path.canonicalize().is_ok_and(|p| !transient(&p))
}
/// An AppImage runs from a new temporary mount (`$APPDIR`) at every launch;
/// the image file (`$APPIMAGE`) is the program that stays put.
pub(crate) fn launched_executable() -> std::io::Result<PathBuf> {
    let current = std::env::current_exe()?;
    Ok(appimage(&current, &|key| std::env::var_os(key)).unwrap_or(current))
}
fn appimage(
    current: &Path,
    variable: &dyn Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let image = variable("APPIMAGE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())?;
    let mount = variable("APPDIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())?;
    current.starts_with(&mount).then_some(image)
}
pub(crate) fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "User home directory unavailable".into())
}
/// The folder Agent HUD's data folder is in, and that folder's name.
pub(crate) fn data_parent(home: &Path) -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"))
}
pub(crate) const DATA_FOLDER: &str = crate::data_folder::LINUX;
/// No earlier data folder elsewhere to move here.
pub(crate) fn legacy_data_parent(_home: &Path) -> Option<PathBuf> {
    None
}
/// The folder of the lock every copy that owns client hooks takes.
pub(crate) fn shared_lock_folder(home: &Path) -> PathBuf {
    caches_dir(home).join("app.agenthud")
}
pub(crate) fn legacy_lock_folder(_home: &Path) -> Option<PathBuf> {
    None
}
pub(crate) fn caches_dir(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".cache"))
}
pub(crate) fn app_support(home: &Path, env: &Environment) -> PathBuf {
    config_home(home, env)
}
/// Where a Claude desktop build keeps its session metadata: the config folder.
pub(crate) fn claude_desktop_bases(home: &Path, env: &Environment) -> Vec<PathBuf> {
    vec![app_support(home, env).join("Claude")]
}
pub(crate) fn application_installed(home: &Path, env: &Environment, name: &str) -> bool {
    application_places(home, env, name)
        .iter()
        .any(|entry| entry.is_file())
}
/// Where an app of this name is looked for: its desktop entry.
pub(crate) fn application_places(home: &Path, env: &Environment, name: &str) -> Vec<PathBuf> {
    let file = format!("{}.desktop", name.to_lowercase().replace(' ', "-"));
    [
        data_home(home, env).join("applications"),
        PathBuf::from("/usr/share/applications"),
    ]
    .map(|dir| dir.join(&file))
    .to_vec()
}
/// No bundle identifiers here.
pub(crate) fn bundle_path(_id: &str) -> Option<PathBuf> {
    None
}
pub(crate) use super::unix::{path_key, shell_reading};
pub(crate) fn registered_bundle(_id: &str) -> bool {
    false
}
/// URL-handler lookup through XDG associations is not implemented.
pub(crate) fn registered_url(_url: &str) -> bool {
    false
}
pub(crate) fn executable_dirs(home: &Path, env: &Environment) -> Vec<PathBuf> {
    let mut dirs = path_entries(env);
    dirs.extend([
        home.join(".local/bin"),
        home.join(".bun/bin"),
        home.join(".npm-global/bin"),
        home.join(".kimi-code/bin"),
        home.join(".zcode/bin"),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
    ]);
    dirs
}
pub(crate) fn discovered_executable(path: &Path) -> bool {
    super::unix::executable(path)
}
pub(crate) fn engine_executable(path: &Path) -> bool {
    super::unix::executable(path)
}
pub(crate) fn configure_command(_command: &mut Command) {}
pub(crate) fn spawn(command: &mut Command) -> std::io::Result<std::process::Child> {
    command.spawn()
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
        let app = [
            "/usr/bin/workbuddy",
            "/opt/workbuddy/workbuddy",
            "/opt/WorkBuddy/workbuddy",
        ]
        .map(PathBuf::from)
        .to_vec();
        return (app.clone(), app);
    }
    let mut paths = Vec::new();
    if name == "kimi" {
        paths.push(super::unix::kimi_code(home, env));
    }
    paths.extend([
        home.join(".local/bin").join(name),
        home.join(".bun/bin").join(name),
        home.join(".claude/local").join(name),
        PathBuf::from("/usr/local/bin").join(name),
    ]);
    if name == "claude" {
        paths.extend(super::unix::newest(
            &home.join(".local/share/claude/versions"),
        ));
    }
    paths.extend(path_entries(env).into_iter().map(|dir| dir.join(name)));
    if name == "opencode" {
        // OpenCode's install script's folder.
        paths.push(home.join(".opencode/bin/opencode"));
    }
    (paths, Vec::new())
}
pub(crate) fn engine_path(home: &Path, env: &Environment) -> String {
    let mut dirs = vec![
        home.join(".bun/bin"),
        home.join(".local/bin"),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
    ];
    dirs.extend(path_entries(env));
    joined_path(dirs)
}
pub(crate) fn reveal_transcript(path: &Path) -> Result<(), String> {
    super::unix::spawn_script(
        include_str!("../../../scripts/linux/reveal-transcript.sh"),
        &[path.as_os_str()],
    )
}
pub(crate) fn legacy_quota_database(_home: &Path) -> Option<PathBuf> {
    None
}
pub(crate) fn processes() -> Result<Vec<ProcessInfo>, String> {
    let mut processes = super::unix::processes(
        include_str!("../../../scripts/linux/process-names.sh"),
        include_str!("../../../scripts/linux/process-arguments.sh"),
    )?;
    // Linux ps `comm` is a truncated basename. /proc gives the executable path,
    // preventing an argument string from masquerading as the executable.
    for process in &mut processes {
        process.executable = std::fs::read_link(format!("/proc/{}/exe", process.pid))
            .ok()
            .and_then(|p| p.into_os_string().into_string().ok())
            .unwrap_or_default();
        // The parent's `comm` is such a name too, not the path of its image.
        process.parent_executable = None;
    }
    processes.retain(|process| !process.executable.is_empty());
    Ok(processes)
}
pub(crate) use processes as codex_processes;
pub(crate) fn process_commands() -> Result<Vec<String>, String> {
    Ok(processes()?.into_iter().map(|p| p.command).collect())
}
/// This user's processes a DeepSeek Harness may run as
/// (`deepseek_plugin::harness_runs`).
pub(crate) fn harness_processes() -> Result<Vec<ProcessInfo>, String> {
    processes()
}
pub(crate) fn listening_ports(pid: u32) -> Result<Vec<u16>, String> {
    super::unix::listening_ports(
        include_str!("../../../scripts/linux/listening-ports.sh"),
        pid,
    )
}

pub(crate) fn source_roots(home: &Path) -> Vec<agent_hud_core::SourceRoot> {
    super::portable_cli_roots(home)
}

// Only the macOS adapter can verify a dedicated Claude Desktop resume worker.
pub(crate) fn desktop_resumes(_pid: i32, _session: &str) -> bool {
    false
}

/// Not implemented on this host: callers fall back to the client's link.
pub(crate) fn open_folder_in_app(_bundle_id: &str, _folder: &std::path::Path) -> bool {
    false
}

/// Not implemented on this host: nothing opens a link in a named app here.
pub(crate) fn open_url_in_app(_bundle_id: &str, _url: &str) -> bool {
    false
}

/// Not implemented on this host: links open in the system's browser.
pub(crate) fn default_browser() -> Option<String> {
    None
}

/// A DeepSeek Harness link opens as any other here: one Harness app is
/// known on this host, so the host with the session open needs no choosing.
pub(crate) fn open_harness_url(url: &str, _host: Option<u32>) -> Result<(), String> {
    open_session_url(url)
}

pub(crate) fn open_session_url(url: &str) -> Result<(), String> {
    super::unix::spawn_script(
        include_str!("../../../scripts/linux/open-session-url.sh"),
        &[std::ffi::OsStr::new(url)],
    )
    .map_err(|_| "The native client could not open this session".into())
}

/// Swift UserDefaults has no native source on this host.
pub(crate) fn legacy_preferences() -> Option<serde_json::Value> {
    None
}

pub(crate) fn prepare_socket_address(_address: &mut libc::sockaddr_un) {}
/// Linux suppresses SIGPIPE per send with MSG_NOSIGNAL instead.
pub(crate) fn suppress_sigpipe(_fd: libc::c_int) {}
pub(crate) const SOCKET_SEND_FLAGS: libc::c_int = libc::MSG_NOSIGNAL;

/// What installs Claude Code's command line here, as its own page gives it.
pub(crate) const CLAUDE_INSTALL: &str = "curl -fsSL https://claude.ai/install.sh | bash";

/// Opens a terminal window that runs `program` with `arguments` in `folder`,
/// for the person to answer it there: the desktop's own terminal
/// (`x-terminal-emulator`), else GNOME's or Konsole.
pub(crate) fn run_in_terminal(
    program: &Path,
    arguments: &[&str],
    folder: &Path,
) -> Result<(), String> {
    let script = super::unix::terminal_script(program, arguments, folder, ".sh")?;
    for (terminal, flag) in [
        ("x-terminal-emulator", "-e"),
        ("gnome-terminal", "--"),
        ("konsole", "-e"),
    ] {
        let mut command = Command::new(terminal);
        command.arg(flag).arg(&script).current_dir(folder);
        if command.spawn().is_ok() {
            return Ok(());
        }
    }
    let _ = std::fs::remove_file(&script);
    Err("No terminal could be opened".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_appimage_names_its_image_file_not_its_mount() {
        let directory = tempfile::tempdir().unwrap();
        let image = directory.path().join("Agent-HUD.AppImage");
        std::fs::write(&image, b"fixture only").unwrap();
        let mount = directory.path().join(".mount_AgentH1");
        let current = mount.join("usr/bin/Agent HUD");
        let variables = |image: std::path::PathBuf, mount: std::path::PathBuf| {
            move |key: &str| match key {
                "APPIMAGE" => Some(image.clone().into_os_string()),
                "APPDIR" => Some(mount.clone().into_os_string()),
                _ => None,
            }
        };
        let found = super::appimage(&current, &variables(image.clone(), mount.clone()));
        assert_eq!(found, Some(image.clone()));
        // Not run from that mount, a missing image, or relative paths: the
        // executable itself stays the program.
        let elsewhere = directory.path().join("bin/Agent HUD");
        assert_eq!(
            super::appimage(&elsewhere, &variables(image.clone(), mount.clone())),
            None
        );
        let missing = directory.path().join("gone.AppImage");
        assert_eq!(
            super::appimage(&current, &variables(missing, mount.clone())),
            None
        );
        assert_eq!(
            super::appimage(&current, &variables("Agent-HUD.AppImage".into(), mount)),
            None
        );
        assert_eq!(super::appimage(&current, &|_: &str| None), None);
    }
}
