//! The ACP helper's process. It is the only program of Agent HUD's that
//! links the protocol's SDK, whose dependencies would otherwise change how
//! all of Agent HUD's own JSON is written (`src/apps/acp/Cargo.toml`).
use agent_hud_core::l10n::tr;
use std::{
    env::consts::EXE_SUFFIX,
    io::{Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
};

/// A running helper: orders go in, events come out, one a line.
pub struct Helper {
    pub orders: Box<dyn Write + Send>,
    pub events: Box<dyn Read + Send>,
    /// None for a test's helper, which is a thread.
    pub process: Option<Child>,
}

/// Starts the helper: production runs the packaged program; tests hand back
/// one in memory.
pub trait Launch: Send + Sync {
    /// Why it cannot start here, for the person; None while it can.
    fn missing(&self) -> Option<String>;
    fn launch(&self) -> Result<Helper, String>;
}

/// The helper this copy of Agent HUD ships, beside its engine.
pub struct PackagedHelper;

const NAME: &str = "agent-hud-acp";

/// Whether a running process's `executable` is the helper, of this copy of
/// Agent HUD or any other: by its file name alone, exactly. Linux writes
/// " (deleted)" behind the name of one replaced while it runs, as an update
/// of the package does.
pub(crate) fn is_helper(executable: &Path) -> bool {
    let name = executable.file_name().and_then(|name| name.to_str());
    name.map(|name| name.strip_suffix(" (deleted)").unwrap_or(name))
        .and_then(|name| name.strip_suffix(EXE_SUFFIX))
        == Some(NAME)
}

impl Launch for PackagedHelper {
    fn missing(&self) -> Option<String> {
        match crate::packaged(NAME) {
            Some(_) => None,
            None => Some(tr!("This copy of Agent HUD is missing its ACP helper.")),
        }
    }

    fn launch(&self) -> Result<Helper, String> {
        let program = crate::packaged(NAME)
            .ok_or_else(|| tr!("This copy of Agent HUD is missing its ACP helper."))?;
        let mut command = Command::new(program);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // What fails, beside the app's own words; nothing to drain.
            .stderr(Stdio::inherit());
        crate::os::configure_command(&mut command);
        let mut process = crate::os::spawn(&mut command).map_err(|error| error.to_string())?;
        Ok(Helper {
            orders: Box::new(process.stdin.take().ok_or("no standard input")?),
            events: Box::new(process.stdout.take().ok_or("no standard output")?),
            process: Some(process),
        })
    }
}
