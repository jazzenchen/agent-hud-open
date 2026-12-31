//! Child processes on macOS and Linux: their pipes read without blocking.
use super::*;
use std::{
    io::Read,
    os::fd::AsRawFd,
    process::{Child, ChildStderr, ChildStdout},
};

/// Turns the child's pipes to non-blocking, so a read takes only what is
/// there. On failure the child is killed.
pub(super) fn prepare(child: &mut Child, stdout: &ChildStdout, stderr: &ChildStderr) -> Result<()> {
    for fd in [stdout.as_raw_fd(), stderr.as_raw_fd()] {
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            let error = std::io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(error.into());
        }
    }
    Ok(())
}

/// A launched client runs in a process group of its own, so a signal to the
/// app's group (its terminal's Ctrl-C, say) does not end it with the app.
pub(super) fn detach(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

/// How a program started for one errand runs (`errand`): under a shell that
/// ends it once the app lets go of the shell's input, which the app's own end
/// does too, so nothing is left should it be killed meanwhile.
pub(super) fn tethered(executable: &Path, arguments: &[String]) -> Result<std::process::Command> {
    use std::os::unix::process::CommandExt;
    // The shell gives up its own hold of the output, whose end then says
    // that the program is gone.
    const SCRIPT: &str = r#""$@" & kept=$!
exec >/dev/null 2>&1
/bin/cat
kill -TERM $kept
wait $kept"#;
    let mut command = std::process::Command::new("/bin/sh");
    command.args(["-c", SCRIPT, "agent-hud-errand"]);
    command.arg(executable).args(arguments);
    // One signal then reaches all of it.
    command.process_group(0);
    Ok(command)
}

/// Whether what `tethered` started ends once its input closes. It is told to, and ends as it does on a signal.
pub(super) const ENDS_BY_ITSELF: bool = true;

/// Ends what `tethered` started, at once.
pub(super) fn cut(child: &mut Child) {
    if let Ok(group) = i32::try_from(child.id()) {
        // SAFETY: a signal to the group `tethered` made, whose leader has not
        // been waited for: its number is still its own.
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
}

/// No job on macOS and Linux: ending a server kills the process it started,
/// and nothing tracks that process's own children (a process group would).
pub(in crate::delivery) struct Job;
impl Job {
    pub(in crate::delivery) fn new() -> Result<Self> {
        Ok(Self)
    }
    pub(in crate::delivery) fn assign(&self, _child: &Child) -> Result<()> {
        Ok(())
    }
}

pub(super) fn drain(pipe: &mut impl Read, bytes: &mut Vec<u8>) -> Result<()> {
    let mut chunk = [0u8; 8192];
    // Bound a single pump even if a child writes continuously.
    for _ in 0..64 {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(size) => {
                if bytes.len() < 256 * 1024 {
                    bytes.extend_from_slice(&chunk[..size.min(256 * 1024 - bytes.len())]);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}
