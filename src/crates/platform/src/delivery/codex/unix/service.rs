//! Codex's shared CLI daemon itself: whether it answers here, and starting
//! it when the person asks (Settings' Codex page). `codex app-server daemon
//! start` starts it as Codex keeps it; remote control is its own switch
//! (`daemon enable-remote-control`), which Agent HUD never turns.
use super::daemon::Cli;
use std::path::Path;
use std::time::{Duration, Instant};

/// The daemon runs on this system.
pub(crate) const SHARED_DAEMON: bool = true;

/// Whether the shared daemon answers on its control socket in `data`.
pub(crate) fn daemon_answers(data: &Path) -> bool {
    let socket = data.join("app-server-control/app-server-control.sock");
    Cli::connect(&socket, Duration::from_secs(2)).is_ok()
}

/// Starts the daemon with `codex`, the person's own command line; done once
/// Codex says so, or with Codex's own words when it does not.
pub(crate) fn start_daemon(codex: &Path) -> Result<(), String> {
    let mut child = std::process::Command::new(codex)
        .args(["app-server", "daemon", "start"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("Codex could not be run: {error}"))?;
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => {
                let mut said = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut stderr, &mut said);
                }
                let said = said.trim();
                return Err(if said.is_empty() {
                    "Codex did not start its background service".into()
                } else {
                    said.chars().take(400).collect()
                });
            }
            Ok(None) if began.elapsed() < Duration::from_secs(60) => {
                std::thread::sleep(Duration::from_millis(200));
            }
            Ok(None) => {
                let _ = child.kill();
                return Err("Codex took too long to start its background service".into());
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}
