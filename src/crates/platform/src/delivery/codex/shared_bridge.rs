//! One Desktop launch gets its own private Windows pipe. Electron's ws
//! takes the literal part before ":/rpc" as Node's IPC path. Using a URL
//! host and //./pipe here would normalize away the dot in the pipe name.
use std::{io, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tungstenite::handshake::{client::Response, machine::TryParse};
use uuid::Uuid;

pub(super) fn pipe_name(id: Uuid) -> String {
    format!(r"\\.\pipe\agenthud-codex-{id}")
}
pub(super) fn desktop_url(id: Uuid) -> String {
    format!("ws+unix:{}:/rpc", pipe_name(id))
}

/// Both endpoints speak WebSocket. Pass the handshake and all frames through
/// unchanged. A successful process spawn alone does not establish a connection.
pub(super) async fn relay(
    desktop: impl AsyncRead + AsyncWrite + Unpin,
    mut input: impl AsyncWrite + Unpin,
    mut output: impl AsyncRead + Unpin,
    connected: impl FnOnce(),
) -> io::Result<()> {
    let (mut from_app, mut to_app) = tokio::io::split(desktop);
    let upstream = tokio::io::copy(&mut from_app, &mut input);
    let downstream = async {
        // A truncated status line does not mean Desktop connected. Forward
        // the complete reply, including any bytes of the first frame.
        let handshake = async {
            let mut bytes = [0; 16 * 1024];
            let mut used = 0;
            while used < bytes.len() {
                let n = output.read(&mut bytes[used..]).await?;
                if n == 0 {
                    return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
                }
                used += n;
                if !bytes[..used].windows(4).any(|w| w == b"\r\n\r\n") {
                    continue;
                }
                to_app.write_all(&bytes[..used]).await?;
                return Ok(
                    matches!(Response::try_parse(&bytes[..used]), Ok(Some((_, response)))
                    if response.status() == 101
                    && response.headers().get("upgrade").is_some_and(|h| h.as_bytes().eq_ignore_ascii_case(b"websocket"))
                    && response.headers().contains_key("sec-websocket-accept")),
                );
            }
            Err(io::Error::from(io::ErrorKind::InvalidData))
        };
        if tokio::time::timeout(Duration::from_secs(15), handshake).await?? {
            connected();
        }
        tokio::io::copy(&mut output, &mut to_app).await
    };
    tokio::select! {
        result = upstream => result.map(|_| ()),
        result = downstream => result.map(|_| ()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use tokio::io::duplex;

    #[test]
    fn the_url_keeps_the_local_named_pipe_literal() {
        let id = Uuid::nil();
        assert_eq!(
            desktop_url(id),
            r"ws+unix:\\.\pipe\agenthud-codex-00000000-0000-0000-0000-000000000000:/rpc"
        );
    }

    #[tokio::test]
    async fn partial_upgrade_does_not_report_a_connection() {
        let (_app, client) = duplex(64);
        let (server, mut daemon) = duplex(64);
        let (output, input) = tokio::io::split(server);
        daemon.write_all(b"HTTP/1.1 101 ").await.unwrap();
        daemon.shutdown().await.unwrap();
        let failure = relay(client, input, output, || panic!("partial upgrade"))
            .await
            .unwrap_err();
        assert_eq!(failure.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[tokio::test]
    async fn desktop_and_daemon_exchange_bytes_and_only_a_real_upgrade_counts() {
        for (status, accepted) in [
            ("101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=", true),
            ("101 Switching Protocols", false),
            ("401 Unauthorized", false),
        ] {
            let (mut app, client) = duplex(256);
            let (server, mut daemon) = duplex(64);
            let (output, input) = tokio::io::split(server);
            let opened = Cell::new(false);
            let response = format!("HTTP/1.1 {status}\r\n\r\n");
            let exercise = async {
                app.write_all(b"GET /rpc HTTP/1.1\r\n\r\n").await.unwrap();
                let mut bytes = [0; 21];
                daemon.read_exact(&mut bytes).await.unwrap();
                assert_eq!(&bytes, b"GET /rpc HTTP/1.1\r\n\r\n");
                assert!(!opened.get());
                for byte in response.bytes() {
                    daemon.write_u8(byte).await.unwrap();
                }
                let mut bytes = vec![0; response.len()];
                app.read_exact(&mut bytes).await.unwrap();
                assert_eq!(bytes, response.as_bytes());
                assert_eq!(opened.get(), accepted);
                app.write_all(&[0x81, 0x80, 0, 0, 0, 0]).await.unwrap();
                let mut frame = [0; 6];
                daemon.read_exact(&mut frame).await.unwrap();
                assert_eq!(frame, [0x81, 0x80, 0, 0, 0, 0]);
                daemon.write_all(&[0x89, 0]).await.unwrap();
                assert_eq!(app.read_u16().await.unwrap(), 0x8900);
                app.shutdown().await.unwrap();
            };
            let exchange =
                async { tokio::join!(relay(client, input, output, || opened.set(true)), exercise) };
            tokio::time::timeout(Duration::from_secs(3), exchange)
                .await
                .unwrap()
                .0
                .unwrap();
        }
    }
}
