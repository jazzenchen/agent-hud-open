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
/// Codex says so, or with Codex's own words when it does not. It starts in
/// the person's login shell, as in their terminal: the daemon keeps that
/// environment, where a Codex set up with a provider's key in a variable
/// finds it (a Linux test computer's every turn failed with "Missing
/// environment variable" when the daemon had Agent HUD's own). Agent HUD
/// reads none of it: the shell runs Codex in its own place.
pub(crate) fn start_daemon(codex: &Path) -> Result<(), String> {
    let (shell, fish) = crate::os::login_shell();
    let script = if fish {
        "exec $argv[1] app-server daemon start"
    } else {
        "exec \"$0\" app-server daemon start"
    };
    let mut child = std::process::Command::new(shell)
        .arg("-ilc")
        .arg(script)
        .arg(codex)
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
                // Codex's own words come last, after anything the shell's
                // start-up files said.
                let said = said.trim();
                let skipped = said.chars().count().saturating_sub(400);
                return Err(if said.is_empty() {
                    "Codex did not start its background service".into()
                } else {
                    said.chars().skip(skipped).collect()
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
