//! Codex Desktop reads its override at process start, including LaunchServices
//! launches. The URL points straight at Codex's per-user Unix socket. No TCP
//! listener, copied credentials, launcher wrapper or HUD relay is involved.
use super::*;
use crate::clients::codex::local_socket::LocalSocket;
use process::{CommandPlan, NativeProcessRunner, ProcessRunner};
use std::io::ErrorKind;
use tungstenite::{Message, WebSocket};

#[cfg(not(test))]
const KEY: &str = "CODEX_APP_SERVER_WS_URL";
// Integration tests exercise launchd without redirecting real Codex launches.
#[cfg(test)]
const KEY: &str = "AGENT_HUD_TEST_CODEX_APP_SERVER_WS_URL";
const TIMEOUT: Duration = Duration::from_secs(5);
fn socket(data: &Path) -> PathBuf {
    data.join("app-server-control/app-server-control.sock")
}

fn url(data: &Path) -> std::result::Result<String, String> {
    let path = socket(data);
    // Node ws splits the Unix path at the first colon. It does not decode
    // percent-escaped path components before connecting.
    let path = path
        .to_str()
        .filter(|p| {
            p.starts_with('/')
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
        })
        .ok_or_else(|| {
            "Codex Desktop cannot use this CODEX_HOME as a Unix socket URL".to_string()
        })?;
    Ok(format!("ws+unix://localhost{path}:/rpc"))
}

fn launchctl(args: &[&str]) -> std::result::Result<String, String> {
    let output = NativeProcessRunner
        .run(&CommandPlan {
            executable: "/bin/launchctl".into(),
            arguments: args.iter().map(|s| s.to_string()).collect(),
            directory: None,
            environment: Default::default(),
            timeout: TIMEOUT,
        })
        .map_err(|e| e.to_string())?;
    if output.timed_out
        || (output.code != Some(0)
            && !(args[0] == "getenv" && output.code == Some(1) && output.stderr.is_empty()))
    {
        return Err(format!(
            "launchctl {} failed: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout)
        .map(|s| s.trim_end().to_owned())
        .map_err(|e| e.to_string())
}

pub(super) fn publish(data: &Path) -> std::result::Result<bool, String> {
    let address = url(data)?;
    let existing = launchctl(&["getenv", KEY])?;
    if existing == address {
        return Ok(false);
    }
    if !existing.is_empty() {
        return Err(
            "Codex Desktop already has another app-server address in the login environment".into(),
        );
    }
    launchctl(&["setenv", KEY, &address])?;
    Ok(true)
}

pub(super) fn withdraw(data: &Path) -> std::result::Result<(), String> {
    if launchctl(&["getenv", KEY])? == url(data)? {
        launchctl(&["unsetenv", KEY])?;
    }
    Ok(())
}

pub(super) fn ready(data: &Path) -> std::result::Result<StdioServer, String> {
    url(data)?;
    if let Ok(server) = open(data, TIMEOUT) {
        return Ok(server);
    }
    let config = StartConfig::find(&crate::os::home_dir()?);
    let program = config.codex().ok_or("Codex was not found")?;
    let output = NativeProcessRunner
        .run(&CommandPlan {
            executable: program,
            arguments: ["app-server", "daemon", "start"].map(String::from).to_vec(),
            directory: None,
            environment: [("CODEX_HOME".into(), data.to_string_lossy().into_owned())].into(),
            timeout: Duration::from_secs(18),
        })
        .map_err(|e| e.to_string())?;
    if output.timed_out || output.code != Some(0) {
        return Err("Could not start the local Codex daemon. Update Codex and try again.".into());
    }
    open(data, TIMEOUT).map_err(|e| e.to_string())
}

pub(super) fn open(data: &Path, timeout: Duration) -> Result<StdioServer> {
    let stream = LocalSocket::connect(&socket(data), timeout)?;
    let (ws, _) = tungstenite::client("ws://localhost/rpc", stream)
        .map_err(|_| Failure::Unavailable("Codex daemon handshake".into()))?;
    StdioServer::connected(Frames(ws), timeout)
}

struct Frames(WebSocket<LocalSocket>);

impl process::Frames for Frames {
    fn post(&mut self, value: Value, deadline: Instant) -> Result<()> {
        self.0.get_mut().set_deadline(deadline);
        self.0
            .send(Message::Text(value.to_string().into()))
            .map_err(|_| Failure::Unavailable("Codex daemon send".into()))
    }
    fn frame(&mut self, wait: Duration) -> Result<Option<Value>> {
        let until = Instant::now() + wait;
        self.0.get_mut().set_deadline(until);
        while Instant::now() < until {
            match self.0.read() {
                Ok(Message::Text(text)) => {
                    return serde_json::from_str(&text)
                        .map(Some)
                        .map_err(|_| Failure::Protocol("Codex daemon JSON".into()))
                }
                Ok(Message::Ping(_) | Message::Pong(_)) => continue,
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) =>
                {
                    return Ok(None)
                }
                _ => return Err(Failure::Unavailable("Codex daemon disconnected".into())),
            }
        }
        Ok(None)
    }
    fn finish_within(&mut self, _wait: Duration) {
        self.end();
    }
    fn end(&mut self) {
        self.0
            .get_mut()
            .set_deadline(Instant::now() + Duration::from_millis(100));
        let _ = self.0.close(None);
    }
}

#[cfg(test)]
#[path = "shared_tests_macos.rs"]
mod tests;
