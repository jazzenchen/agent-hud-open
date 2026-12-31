//! Codex's own `app-server proxy` forwards raw bytes from stdio to the
//! user's daemon. Only this per-connection proxy belongs to our job.
use super::*;
use agent_hud_core::l10n::tr;
use std::{
    io::{self, Cursor, Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
};

/// Only report a permissions or version problem when Codex says so.
/// Its output may also contain unrelated warnings and private paths.
pub(super) fn check_start(output: &process::ProcessOutput) -> std::result::Result<(), String> {
    if output.timed_out {
        return Err(tr!(
            "Starting the Codex sharing service timed out. Try again."
        ));
    }
    if output.code == Some(0) {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("start the Windows daemon from a non-elevated terminal") {
        return Err(tr!("Codex won't start sharing with administrator privileges. Run Agent HUD and Codex as a standard Windows user."));
    }
    if ["app-server", "daemon", "start"]
        .iter()
        .any(|name| stderr.contains(&format!("unrecognized subcommand '{name}'")))
    {
        return Err(tr!("This Codex CLI does not support sharing. Update Codex or choose a newer CLI in Settings."));
    }
    Err(tr!(
        "Could not connect to the Codex sharing service. Try again."
    ))
}

pub(super) fn frames(data: &Path, timeout: Duration) -> Result<Box<dyn process::Frames>> {
    if !data.is_absolute() || timeout.is_zero() {
        return Err(Failure::InvalidInput(
            "Codex proxy profile or timeout".into(),
        ));
    }
    let home = crate::os::home_dir().map_err(Failure::Unavailable)?;
    let program = StartConfig::find(&home)
        .codex()
        .ok_or_else(|| Failure::Unavailable("Codex executable".into()))?;
    let stream = Proxy::start(command(&program)?, data, timeout)?;
    super::ws::connect(stream, Proxy::set_deadline)
}

fn command(program: &Path) -> Result<Command> {
    if !program.is_absolute() {
        return Err(Failure::InvalidInput("Codex executable path".into()));
    }
    crate::os::engine_command(program, &["app-server", "proxy"]).map_err(Failure::Unsupported)
}

// Windows child pipes are blocking. Keep one read pump with bounded
// buffering and allow only one outstanding write, acknowledged in full.
struct Proxy {
    child: Child,
    job: Option<process::Job>,
    deadline: Instant,
    output: Receiver<Vec<u8>>,
    pending: Cursor<Vec<u8>>,
    input: Sender<Vec<u8>>,
    written: Receiver<io::Result<()>>,
}

impl Proxy {
    fn start(mut command: Command, data: &Path, timeout: Duration) -> Result<Self> {
        let deadline = Instant::now() + timeout;
        command
            .env("CODEX_HOME", data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        crate::os::configure_command(&mut command);
        let job = process::Job::new()?;
        let child = crate::os::spawn(&mut command)?;
        let (send, output) = mpsc::sync_channel(8);
        let (input, queued) = mpsc::channel::<Vec<u8>>();
        let (done, written) = mpsc::channel();
        // Take ownership before any fallible setup, including assigning the
        // job and starting the pumps. A failed handshake drops this too.
        let mut stream = Self {
            child,
            job: Some(job),
            deadline,
            output,
            pending: Cursor::default(),
            input,
            written,
        };
        stream.job.as_ref().unwrap().assign(&stream.child)?;
        let mut stdout = stream.child.stdout.take().expect("piped stdout");
        let mut stdin = stream.child.stdin.take().expect("piped stdin");
        thread::Builder::new().spawn(move || {
            let mut buf = [0; 16 * 1024];
            loop {
                match stdout.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if send.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        })?;
        thread::Builder::new().spawn(move || {
            for bytes in queued {
                let result = stdin.write_all(&bytes).and_then(|()| stdin.flush());
                if done.send(result).is_err() {
                    break;
                }
            }
        })?;
        Ok(stream)
    }

    fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = deadline;
    }

    fn remaining(&self) -> io::Result<Duration> {
        if self.job.is_none() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| io::ErrorKind::TimedOut.into())
    }

    fn end(&mut self) {
        if self.job.take().is_some() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

impl Read for Proxy {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let left = self.remaining()?;
        if self.pending.position() as usize == self.pending.get_ref().len() {
            self.pending = match self.output.recv_timeout(left) {
                Ok(chunk) => Cursor::new(chunk),
                Err(RecvTimeoutError::Timeout) => return Err(io::ErrorKind::TimedOut.into()),
                Err(RecvTimeoutError::Disconnected) => return Ok(0),
            };
        }
        self.pending.read(buf)
    }
}

impl Write for Proxy {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.remaining()?;
        self.input
            .send(buf.to_vec())
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        let wait = self.deadline.saturating_duration_since(Instant::now());
        match self.written.recv_timeout(wait) {
            Ok(Ok(())) => Ok(buf.len()),
            failure => {
                // Never reuse a stream after a partial or unconfirmed write.
                self.end();
                Err(match failure {
                    Ok(Err(e)) => e,
                    Err(RecvTimeoutError::Timeout) => io::ErrorKind::TimedOut.into(),
                    _ => io::ErrorKind::BrokenPipe.into(),
                })
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        // Each acknowledged write has already flushed the pipe.
        Ok(())
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(test)]
#[path = "shared_proxy_tests.rs"]
mod tests;
