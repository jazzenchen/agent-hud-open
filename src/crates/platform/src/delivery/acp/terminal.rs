//! Resume a finished terminal conversation for one human message. The
//! CLI's store stays separate from starts and from their recovery journal.
//! The helper holds the CLI presence lock and drops its process at turn end.
use super::{AcpDriver, AcpError};
use crate::delivery::{antigravity, antigravity_cascade_id, LocalClients, Provider};
use agent_hud_agents::antigravity::{
    acp::{CLI_FOLDER, RESUME_OLDEST},
    process, transcript,
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const AGY: Provider = Provider::Antigravity;

impl LocalClients {
    /// Hold subsequent human sends until the fresh server releases its lock.
    pub(in crate::delivery) fn terminal_turn(&self, provider: Provider, session: &str) -> bool {
        provider == AGY
            && self
                .acp
                .as_ref()
                .is_some_and(|a| a.running(provider, session))
            && self.external_cli(session)
    }

    /// Cached session rows depend on both the CLI route and the takeover switch.
    pub fn antigravity_cli_takeover_enabled(&self) -> bool {
        self.takes_over(AGY) && self.server_ready(AGY)
    }

    /// For presentation only. Recheck the store and lock at dispatch.
    pub(in crate::delivery) fn cli_available(&self, session: &str) -> bool {
        self.antigravity_cli_takeover_enabled()
            && self.acp.as_ref().is_some_and(|driver| {
                driver.running(AGY, session)
                    || driver
                        .terminal_folder(antigravity_cascade_id(session))
                        .is_some()
            })
    }

    pub(in crate::delivery) fn external_cli(&self, session: &str) -> bool {
        let Some(driver) = self.acp.as_ref() else {
            return antigravity::of_command_line(session);
        };
        antigravity::command_line::only_in(&driver.gemini_home(), antigravity_cascade_id(session))
            && !driver.is_own(AGY, session)
    }
}

impl AcpDriver {
    fn presence(&self, id: &str) -> PathBuf {
        self.gemini_home()
            .join(CLI_FOLDER)
            .join("presence")
            .join(format!("{id}.lock"))
    }

    fn terminal_folder(&self, id: &str) -> Option<PathBuf> {
        // agy ignores GEMINI_CLI_HOME for ACP. Never resume an id found
        // in a different home or shared by two stores.
        let home = self.gemini_home();
        if home != self.config.home.join(".gemini")
            || !antigravity::command_line::only_in(&home, id)
            || home.join(CLI_FOLDER).is_symlink()
        {
            return None;
        }
        let path = self.presence(id);
        if path.is_symlink() {
            return None;
        }
        let lock = File::open(path).ok()?;
        lock.try_lock_shared().ok()?;
        let daemon = home.join(CLI_FOLDER).join("daemon/cli-server.lock");
        match File::open(daemon) {
            Ok(file) => file.try_lock_shared().ok()?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return None,
        }
        self.root_folder(CLI_FOLDER, id)
    }

    pub(super) fn resume_terminal(&self, session: &str, text: &str) -> Result<(), AcpError> {
        let (acp, mut command) = self.installed(AGY)?;
        let id = (acp.server_session)(session);
        let busy = || {
            AcpError::InUse(format!(
                "{}: close the terminal conversation before sending",
                crate::delivery::undelivered::NOT_STARTED_HERE
            ))
        };
        let cwd = self.terminal_folder(id).ok_or_else(busy)?;
        // Other editors' ACP servers need not respect presence locks and
        // can keep stale copies even after session/close.
        if self.executable.is_none()
            && crate::os::processes()
                .map_err(AcpError::Failed)?
                .iter()
                .any(|p| external_server(Path::new(&p.executable), &p.command))
        {
            return Err(busy());
        }
        command.arguments = vec!["acp".into(), "--app-data-dir".into(), CLI_FOLDER.into()];
        command.lock = Some(self.presence(id));
        command.grace_ms = Some(0);
        command.oldest = Some(RESUME_OLDEST.into());
        self.send_with(AGY, id, &cwd, text.into(), &command, &Default::default()).map_err(|error| match error {
            AcpError::Old(version) => AcpError::Unsupported(format!("Resuming a terminal session requires agy {RESUME_OLDEST} or later (found {version})")),
            other => other,
        })
    }
}

fn external_server(executable: &Path, command: &str) -> bool {
    if !process::is_command_line_process(executable) {
        return false;
    }
    let mut args = command.split_whitespace();
    if !args.any(|arg| arg == "acp") {
        return false;
    }
    while let Some(arg) = args.next() {
        if matches!(arg, "--app-data-dir" | "--app_data_dir") {
            return args.next() != Some(agent_hud_agents::antigravity::acp::OWN_FOLDER);
        }
    }
    true
}

/// A free lock alone can also mean a process died mid-turn. Require the
/// transcript's last completed response to match the last persisted step.
pub(super) fn finished(db: &rusqlite::Connection, path: &Path, id: &str) -> bool {
    let last = db.query_row(
        "SELECT MAX(idx) FROM steps WHERE EXISTS (SELECT 1 FROM trajectory_meta WHERE cascade_id = ?)",
        [id], |row| row.get::<_, i64>(0),
    );
    let Ok(index) = last else { return false };
    let Some(store) = path.parent().and_then(Path::parent) else {
        return false;
    };
    let log = store
        .join("brain")
        .join(id)
        .join(".system_generated/logs")
        .join(transcript::FULL);
    let log = transcript::preferred_path(&log, Path::is_file);
    let Ok(mut file) = File::open(log) else {
        return false;
    };
    let Ok(len) = file.metadata().map(|m| m.len()) else {
        return false;
    };
    let mut buf = Vec::new();
    // This also runs when listing sessions. Most final rows fit in 8 KiB.
    for limit in [8192, 1024 * 1024] {
        let start = len.saturating_sub(limit);
        buf.clear();
        if file.seek(SeekFrom::Start(start)).is_err()
            || (&mut file).take(limit).read_to_end(&mut buf).is_err()
        {
            return false;
        }
        while buf.last() == Some(&b'\n') {
            buf.pop();
        }
        if let Some(pos) = buf.iter().rposition(|b| *b == b'\n') {
            return completed(&buf[pos + 1..], index);
        }
        if start == 0 {
            return completed(&buf, index);
        }
    }
    false
}

fn completed(line: &[u8], index: i64) -> bool {
    let Ok(row) = serde_json::from_slice::<serde_json::Value>(line) else {
        return false;
    };
    row["step_index"].as_i64() == Some(index)
        && (matches!(row["status"].as_str(), Some("CANCELED" | "ERROR"))
            || (row["type"] == "PLANNER_RESPONSE"
                && row["status"] == "DONE"
                && row["tool_calls"].as_array().is_none_or(Vec::is_empty)))
}
