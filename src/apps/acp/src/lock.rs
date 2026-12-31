//! The lock on an agent's data folder: for an agent two of whose servers
//! must not work in one folder at a time, whichever copy of Agent HUD
//! started them. The system lets go of it when this helper ends, however
//! that happens.
use crate::wire::{AcpError, AgentCommand};

/// The command's lock, held: none where it names none. Refused while
/// another process holds it, and where it cannot be made.
pub fn held(command: &AgentCommand) -> Result<Option<std::fs::File>, AcpError> {
    let Some(path) = &command.lock else {
        return Ok(None);
    };
    let existing = command.grace_ms == Some(0);
    let taken = || {
        if existing {
            return AcpError::InUse("The terminal conversation is already in use".into());
        }
        AcpError::Unsupported(format!(
            "another copy of Agent HUD on this computer is using {} now",
            command.client
        ))
    };
    let failed = |error: std::io::Error| {
        AcpError::Unsupported(format!(
            "{}'s lock could not be opened: {error}",
            command.client
        ))
    };
    if let Some(folder) = path.parent().filter(|_| !existing) {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let file = std::fs::OpenOptions::new()
        .create(!existing)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Err(taken()),
        Err(std::fs::TryLockError::Error(error)) => Err(failed(error)),
    }
}
