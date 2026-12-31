//! Codex on this computer: its data folder, and where a terminal's Codex
//! runs, which the Codex daemon's control socket says on macOS and Linux.
// The daemon's control socket is a Unix socket; Windows reads none.
#[cfg(unix)]
mod daemon;
#[cfg(windows)]
#[path = "daemon_windows.rs"]
mod daemon;
#[cfg(unix)]
pub(crate) mod local_socket;

use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

/// Codex's data folder: `CODEX_HOME`, or `~/.codex`.
pub fn data_directory() -> Result<PathBuf, String> {
    Ok(data_directory_in(
        &crate::os::home_dir()?,
        &std::env::vars().collect(),
    ))
}

/// Resolve a relative CODEX_HOME before a child changes to the thread's
/// project. Its sessions, app-server, hooks and queue must use the same home.
pub fn data_directory_in(home: &Path, env: &HashMap<String, String>) -> PathBuf {
    let path = crate::os::variable(env, "CODEX_HOME").unwrap_or_else(|| home.join(".codex"));
    std::path::absolute(&path).unwrap_or(path)
}

/// A Codex TUI served by the Codex daemon: the terminal it runs in, when the
/// host can read that process's environment.
pub(crate) fn daemon_terminal(
    session: &str,
    home: &Path,
    env: &HashMap<String, String>,
) -> Option<Value> {
    if !crate::os::READS_PROCESS_ENVIRONMENT || !crate::hooks::origins::is_uuid(session) {
        return None;
    }
    let port = daemon::daemon_tui_port_for(session, home, env)?;
    let (args, env) =
        crate::os::codex_cli_on_port(port, &["TERM_PROGRAM", "ITERM_SESSION_ID", "TMUX"])?;
    if agent_hud_agents::codex::process::invocation(&args) != "cli" {
        return None;
    }
    crate::hooks::origins::iterm_session(&env)
}

#[cfg(test)]
mod tests {
    use super::data_directory_in;

    #[test]
    fn codex_profiles_are_fixed_before_launching_in_another_directory() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let profile =
            |value: &str| data_directory_in(home, &[("CODEX_HOME".into(), value.into())].into());
        assert_eq!(profile(""), home.join(".codex"));
        assert_eq!(profile("   "), home.join(".codex"));
        assert_eq!(
            profile("profiles/工作 A"),
            std::env::current_dir().unwrap().join("profiles/工作 A")
        );
        let custom = home.join("another profile");
        assert_eq!(profile(&format!(" {} ", custom.display())), custom);
    }
}
