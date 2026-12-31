//! The URL is the HTTP upgrade target on an already connected local stream.
//! Both the Unix socket and Codex's byte proxy speak this same protocol.
use super::*;
use std::io::{ErrorKind, Read, Write};
use tungstenite::{Message, WebSocket};

pub(super) fn connect<T: Read + Write + Send + 'static>(
    stream: T,
    set_deadline: fn(&mut T, Instant),
) -> Result<Box<dyn process::Frames>> {
    let (socket, _) = tungstenite::client("ws://localhost/rpc", stream).map_err(|e| match e {
        tungstenite::HandshakeError::Failure(tungstenite::Error::Io(error)) => error.into(),
        _ => Failure::Protocol("Codex daemon handshake".into()),
    })?;
    Ok(Box::new(Frames {
        socket: Some(socket),
        set_deadline,
    }))
}

struct Frames<T> {
    socket: Option<WebSocket<T>>,
    set_deadline: fn(&mut T, Instant),
}

impl<T: Read + Write> Frames<T> {
    fn socket(&mut self, deadline: Instant) -> Result<&mut WebSocket<T>> {
        let socket = self
            .socket
            .as_mut()
            .ok_or_else(|| Failure::Io("Codex daemon disconnected".into()))?;
        (self.set_deadline)(socket.get_mut(), deadline);
        Ok(socket)
    }
}

impl<T: Read + Write + Send> process::Frames for Frames<T> {
    fn post(&mut self, value: Value, deadline: Instant) -> Result<()> {
        self.socket(deadline)?
            .send(Message::Text(value.to_string().into()))
            .map_err(|e| match e {
                tungstenite::Error::Io(error) => error.into(),
                _ => Failure::Io("Codex daemon send".into()),
            })
    }
    fn frame(&mut self, wait: Duration) -> Result<Option<Value>> {
        let until = Instant::now() + wait;
        let socket = self.socket(until)?;
        while Instant::now() < until {
            match socket.read() {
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
                Err(tungstenite::Error::Capacity(error)) => {
                    return Err(Failure::Protocol(format!("Codex daemon response: {error}")))
                }
                Err(error) => return Err(Failure::Io(format!("Codex daemon read: {error}"))),
                Ok(Message::Close(_)) => {
                    return Err(Failure::Io("Codex daemon disconnected".into()))
                }
                Ok(_) => return Err(Failure::Protocol("Unexpected Codex daemon frame".into())),
            }
        }
        Ok(None)
    }
    fn finish_within(&mut self, wait: Duration) {
        // Drop the stream here even when the close frame fails. For a proxy
        // this releases the client process immediately, never the daemon.
        if let Some(mut socket) = self.socket.take() {
            let deadline = Instant::now() + wait.min(Duration::from_millis(100));
            (self.set_deadline)(socket.get_mut(), deadline);
            let _ = socket.close(None);
        }
    }
    fn end(&mut self) {
        self.finish_within(Duration::from_millis(100));
    }
}
