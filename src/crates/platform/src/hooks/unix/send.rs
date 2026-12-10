//! A callback's side of the channel: its message sent to the app, and the
//! answer read back.
use super::super::{
    held::{self, Exchange},
    socket_path, PAYLOAD_LIMIT,
};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};

/// A report to the app, and its reply. A permission request goes through
/// `exchange` (`held::ask_app`), which can wait for the next app.
pub(crate) fn send(
    data: &Path,
    source: &str,
    flag: &str,
    payload: &Value,
) -> Result<Option<Value>, String> {
    if flag == "--permission-hook" {
        return Ok(held::ask_app(data, source, flag, payload));
    }
    let mut stream = connect(data, source, flag, payload, Duration::from_secs(3))?;
    let mut response = Vec::new();
    (&mut stream)
        .take((PAYLOAD_LIMIT + 1) as u64)
        .read_to_end(&mut response)
        .map_err(|_| "Hook response did not complete")?;
    if response.len() > PAYLOAD_LIMIT {
        return Err("Hook response is too large".into());
    }
    if response.is_empty() {
        Ok(None)
    } else {
        serde_json::from_slice(&response)
            .map(Some)
            .map_err(|_| "Invalid hook response".into())
    }
}

fn connect(
    data: &Path,
    source: &str,
    flag: &str,
    payload: &Value,
    read_timeout: Duration,
) -> Result<UnixStream, String> {
    let message = json!({"source":source,"flag":flag,"payload":payload});
    let mut bytes = serde_json::to_vec(&message).unwrap();
    bytes.push(b'\n');
    if bytes.len() > PAYLOAD_LIMIT {
        return Err("Hook callback is too large".into());
    }
    let mut stream = UnixStream::connect(socket_path(data))
        .map_err(|_| "Agent HUD hooks are disabled or not running")?;
    // Both timeouts before the message goes: the app can answer and close its
    // side at once (approving automatically), and macOS refuses a timeout on
    // a socket whose peer has closed, which lost that answer.
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|_| "Hook timeout unavailable")?;
    stream
        .set_read_timeout(Some(read_timeout))
        .map_err(|_| "Hook timeout unavailable")?;
    stream
        .write_all(&bytes)
        .map_err(|_| "Hook callback failed")?;
    Ok(stream)
}

/// One permission request handed to the app, and how the app answered it.
/// An error means no app took it.
pub(crate) fn exchange(
    data: &Path,
    source: &str,
    flag: &str,
    payload: &Value,
    settled: &mut dyn FnMut() -> bool,
) -> Result<Exchange, String> {
    let mut stream = connect(data, source, flag, payload, Duration::from_millis(100))?;
    // Keep the write side open: EOF means the waiting CLI was cancelled. The
    // JSONL request already frames its payload without requiring a half-close.
    let mut response = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(86_405);
    loop {
        if settled() || std::time::Instant::now() >= deadline {
            return Ok(Exchange::Nothing);
        }
        let mut chunk = [0u8; 8192];
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                response.extend_from_slice(&chunk[..n]);
                if response.len() > PAYLOAD_LIMIT {
                    return Err("Hook response is too large".into());
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) =>
            {
                continue
            }
            // The app's side reset: it went away.
            Err(_) => return Ok(Exchange::Gone),
        }
    }
    if response.is_empty() {
        return Ok(Exchange::Gone);
    }
    serde_json::from_slice(&response)
        .map(held::reply)
        .map_err(|_| "Invalid hook response".into())
}
