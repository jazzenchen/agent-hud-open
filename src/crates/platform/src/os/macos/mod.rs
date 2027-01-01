pub(crate) use super::unix::folders::{is_reparse_point, link_folder, other_volume};
#[cfg(any(test, feature = "fixtures"))]
pub(crate) use super::unix::stand_in_executable;
pub(crate) use super::unix::{
    engine_command, environment_value, hook_configuration, hook_text, is_shell, owned_by_user,
    owner_only, private_append, private_directory, private_file, read_stdin, small_file,
    user_transcript,
};
use super::{joined_path, path_entries, Environment, ProcessInfo};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
pub(crate) mod gemini;
mod git;
pub(crate) use git::git_command;
mod app_cookies;
mod apps;
mod engines;
mod holder;
mod launch_services;
mod legacy_history;
mod process;
pub(crate) use super::unix::ending::{end_process, settle_terminal, ENDS_PROCESSES};
pub(crate) use holder::{codex_writer_lookup, file_holder, file_holder_pid};
mod secrets;
pub(crate) use app_cookies::{app_cookie, app_secret, unseal_safe_storage};
pub(crate) use apps::{activate_app, app_running, launch_app, ACTIVATES_APPS};
pub(crate) use engines::engine_places;
pub use launch_services::registered_applications;
pub(crate) use launch_services::{default_browser, registered_bundle, registered_url};
pub(crate) use process::{
    app_ancestors, codex_cli_on_port, desktop_resumes, parent_processes, process_runs,
    process_stamp, process_start, terminal_io, terminal_of,
};
pub(crate) use secrets::stored_secret;
/// Darwin exposes another process's environment through KERN_PROCARGS2.
pub(crate) const READS_PROCESS_ENVIRONMENT: bool = true;
/// Returning to a Claude Code background job moves it into the desktop app
/// (`claude stop`, then `claude://resume`), verified with Claude Code 2.1.300.
pub(crate) const MOVES_CLAUDE_JOBS: bool = true;
/// A Claude Desktop Project thread opens from its `claude://` link, sent to
/// Claude itself so the link keeps its `?thread=` (agent-hud-open #43).
pub(crate) const OPENS_CLAUDE_PROJECTS: bool = true;
mod legacy_preferences;
pub(crate) fn legacy_preferences() -> Option<serde_json::Value> {
    legacy_preferences::read()
}
/// `text` as this file system compares folder names: plain text, with no
/// trailing separator. Letter case is kept: a case-sensitive volume keeps two
/// folders apart that differ in case only.
pub(crate) fn comparable_folder(text: &str) -> String {
    text.trim_end_matches('/').to_owned()
}
pub(crate) const VALIDATION: &str = "macos-live-verified";
pub(crate) const PORTABLE_VALIDATION: &str = "live-verified";
/// The operating system whose facts the agents' descriptors give here.
pub(crate) const OS: agent_hud_agents::Os = agent_hud_agents::Os::MacOs;
pub(crate) const LEGACY_MAC_HISTORY: bool = true;
pub(crate) const INTEGRATIONS_FOLLOW_EXECUTABLE: bool = true;
pub(crate) fn hook_program_available(path: &Path) -> bool {
    path.is_file()
}
pub(crate) fn launched_executable() -> std::io::Result<PathBuf> {
    std::env::current_exe()
}
pub(crate) fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "User home directory unavailable".into())
}
/// The folder Agent HUD's data folder is in, and that folder's name.
pub(crate) fn data_parent(home: &Path) -> PathBuf {
    home.join("Library/Application Support")
}
pub(crate) const DATA_FOLDER: &str = crate::data_folder::MAC;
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
    home.join("Library/Caches")
}
pub(crate) fn app_support(home: &Path, _env: &Environment) -> PathBuf {
    home.join("Library/Application Support")
}
/// Where the Claude desktop app keeps its session metadata.
pub(crate) fn claude_desktop_bases(home: &Path, env: &Environment) -> Vec<PathBuf> {
    vec![app_support(home, env).join("Claude")]
}
pub(crate) fn application_installed(home: &Path, env: &Environment, name: &str) -> bool {
    application_places(home, env, name)
        .iter()
        .any(|app| app.is_dir())
}
/// Where an app of this name is looked for.
pub(crate) fn application_places(home: &Path, _env: &Environment, name: &str) -> Vec<PathBuf> {
    [PathBuf::from("/Applications"), home.join("Applications")]
        .map(|dir| dir.join(format!("{name}.app")))
        .to_vec()
}
/// Where Launch Services has the app with this bundle identifier.
pub(crate) fn bundle_path(id: &str) -> Option<PathBuf> {
    registered_applications(id).into_iter().next()
}
pub(crate) use super::unix::{path_key, shell_reading};
pub(crate) fn executable_dirs(home: &Path, env: &Environment) -> Vec<PathBuf> {
    let mut dirs = path_entries(env);
    dirs.extend([
        home.join(".local/bin"),
        home.join(".bun/bin"),
        home.join(".npm-global/bin"),
        home.join(".kimi-code/bin"),
        home.join(".zcode/bin"),
        home.join(".qodersec/bin"),
        home.join(".qoder/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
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
pub(crate) fn engine_path(home: &Path, env: &Environment) -> String {
    let mut dirs = vec![
        home.join(".bun/bin"),
        home.join(".local/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
    ];
    dirs.extend(path_entries(env));
    joined_path(dirs)
}
pub(crate) fn reveal_transcript(path: &Path) -> Result<(), String> {
    super::unix::spawn_script(
        include_str!("../../../scripts/macos/reveal-transcript.sh"),
        &[path.as_os_str()],
    )
}
pub(crate) fn legacy_quota_database(home: &Path) -> Option<PathBuf> {
    legacy_history::quota_database(home)
}
const PROCESS_ARGUMENTS: &str = include_str!("../../../scripts/macos/process-arguments.sh");

/// Command-only discovery needs no second ps for executable names.
pub(crate) fn process_commands() -> Result<Vec<String>, String> {
    let listing = super::unix::user_listing(PROCESS_ARGUMENTS)?;
    Ok(super::unix::rows(&listing)
        .into_values()
        .map(str::to_owned)
        .collect())
}
pub(crate) fn processes() -> Result<Vec<ProcessInfo>, String> {
    super::unix::processes(
        include_str!("../../../scripts/macos/process-names.sh"),
        PROCESS_ARGUMENTS,
    )
}
pub(crate) use processes as codex_processes;
/// This user's processes a DeepSeek Harness may run as
/// (`deepseek_plugin::harness_runs`).
pub(crate) fn harness_processes() -> Result<Vec<ProcessInfo>, String> {
    processes()
}
pub(crate) fn listening_ports(pid: u32) -> Result<Vec<u16>, String> {
    super::unix::listening_ports(
        include_str!("../../../scripts/macos/listening-ports.sh"),
        pid,
    )
}

pub(crate) fn source_roots(home: &Path) -> Vec<agent_hud_core::SourceRoot> {
    super::portable_cli_roots(home)
}

/// Opens `folder` in the app `bundle_id`, as Finder would: an app built on
/// VS Code asks before it opens a folder from its `file` link, never from this.
pub(crate) fn open_folder_in_app(bundle_id: &str, folder: &std::path::Path) -> bool {
    folder.is_absolute()
        && folder.is_dir()
        && super::unix::spawn_script(
            include_str!("../../../scripts/macos/open-in-app.sh"),
            &[std::ffi::OsStr::new(bundle_id), folder.as_os_str()],
        )
        .is_ok()
}

/// Opens `url` in the app `bundle_id` rather than in whatever handles its
/// scheme.
pub(crate) fn open_url_in_app(bundle_id: &str, url: &str) -> bool {
    super::unix::spawn_script(
        include_str!("../../../scripts/macos/open-in-app.sh"),
        &[std::ffi::OsStr::new(bundle_id), std::ffi::OsStr::new(url)],
    )
    .is_ok()
}

/// A DeepSeek Harness link opens as any other here: one Harness app is
/// known on this host, so the host with the session open needs no choosing.
pub(crate) fn open_harness_url(url: &str, _host: Option<u32>) -> Result<(), String> {
    open_session_url(url)
}

pub(crate) fn open_session_url(url: &str) -> Result<(), String> {
    super::unix::spawn_script(
        include_str!("../../../scripts/macos/open-session-url.sh"),
        &[std::ffi::OsStr::new(url)],
    )
    .map_err(|_| "The native client could not open this session".into())
}

/// Darwin's sockaddr_un carries its own length.
pub(crate) fn prepare_socket_address(address: &mut libc::sockaddr_un) {
    address.sun_len = std::mem::size_of::<libc::sockaddr_un>() as _;
}
/// Darwin has no MSG_NOSIGNAL; a write to a closed peer must not raise SIGPIPE.
pub(crate) fn suppress_sigpipe(fd: libc::c_int) {
    let on: libc::c_int = 1;
    unsafe {
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_NOSIGPIPE,
            (&on as *const libc::c_int).cast(),
            std::mem::size_of_val(&on) as _,
        );
    }
}
pub(crate) const SOCKET_SEND_FLAGS: libc::c_int = 0;

#[cfg(test)]
mod tests;

/// What installs Claude Code's command line here, as its own page gives it.
pub(crate) const CLAUDE_INSTALL: &str = "curl -fsSL https://claude.ai/install.sh | bash";

/// Opens a Terminal window that runs `program` with `arguments` in `folder`,
/// for the person to answer it there: a `.command` file Terminal opens as
/// Finder would, which needs no permission to control Terminal. The file
/// removes itself as it starts.
pub(crate) fn run_in_terminal(
    program: &Path,
    arguments: &[&str],
    folder: &Path,
) -> Result<(), String> {
    let script = super::unix::terminal_script(program, arguments, folder, ".command")?;
    let opened = Command::new("/usr/bin/open")
        .args(["-b", "com.apple.Terminal"])
        .arg(&script)
        .status()
        .map_err(|_| "Terminal could not be opened".to_owned())?;
    if opened.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(&script);
        Err("Terminal could not be opened".into())
    }
}
