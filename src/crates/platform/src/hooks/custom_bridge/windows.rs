//! Same-user Windows Named Pipe transport for the Custom Agent Bridge and its
//! full-duplex Chrome Native Messaging stdio relay.
use super::{
    handle_upstream_message, parse_hello, BridgeHub, HelloOutcome, HELLO_TIMEOUT, LINE_LIMIT,
    MAX_CONNECTIONS,
};
use crate::hooks::{reminders::Reminders, Wake};
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer},
    sync::{mpsc, watch},
};

const CHANNEL: &str = "custom-bridge";

/// Deterministic per-user Named Pipe path for the Custom Agent Bridge.
pub fn pipe_name(data: &Path) -> Result<String, String> {
    crate::os::pipe::name(data, CHANNEL)
}

pub struct Server {
    path: PathBuf,
    running: Arc<AtomicBool>,
    hub: Arc<BridgeHub>,
    stop: watch::Sender<bool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    pub(in crate::hooks) fn start(
        data: &Path,
        hub: Arc<BridgeHub>,
        reminders: Reminders,
        wake: Wake,
    ) -> Result<Self, String> {
        hub.ensure_data_dir(data);
        crate::os::private_directory(data)?;
        let name = pipe_name(data)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .max_blocking_threads(64)
            .build()
            .map_err(|_| "Custom bridge named-pipe runtime is unavailable")?;
        let initial = {
            let _entered = runtime.enter();
            crate::os::pipe::pipe(&name, true)?
        };
        let running = Arc::new(AtomicBool::new(true));
        let active = Arc::clone(&running);
        let (stop, mut stopped) = watch::channel(false);
        let worker_hub = Arc::clone(&hub);
        let data_dir = data.to_path_buf();
        let path = PathBuf::from(&name);
        let thread = std::thread::Builder::new()
            .name("agenthud-custom-bridge".into())
            .spawn(move || {
                runtime.block_on(async move {
                    let mut listener = initial;
                    let mut jobs = tokio::task::JoinSet::new();
                    loop {
                        let connected = tokio::select! {
                            _ = stopped.changed() => break,
                            result = listener.connect() => result,
                        };
                        if connected.is_err() || !active.load(Ordering::Acquire) {
                            break;
                        }
                        while jobs.try_join_next().is_some() {}
                        if jobs.len() >= MAX_CONNECTIONS {
                            tokio::select! {
                                _ = stopped.changed() => break,
                                _ = jobs.join_next() => {},
                            }
                            while jobs.try_join_next().is_some() {}
                        }
                        let next = match crate::os::pipe::pipe(&name, false) {
                            Ok(next) => next,
                            Err(_) => break,
                        };
                        let stream = std::mem::replace(&mut listener, next);
                        jobs.spawn(serve_connection(
                            stream,
                            data_dir.clone(),
                            Arc::clone(&worker_hub),
                            reminders.clone(),
                            wake.clone(),
                            stopped.clone(),
                        ));
                    }
                    active.store(false, Ordering::Release);
                    worker_hub.disconnect_all();
                    jobs.abort_all();
                    while jobs.join_next().await.is_some() {}
                });
                runtime.shutdown_timeout(Duration::from_secs(2));
            })
            .map_err(|_| "Custom bridge named-pipe worker could not start")?;
        Ok(Self {
            path,
            running,
            hub,
            stop,
            thread: Some(thread),
        })
    }

    pub fn is_listening(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.hub.disconnect_all();
        let _ = self.stop.send(true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct AsyncLineReader<R> {
    reader: R,
    buf: Vec<u8>,
}

enum AsyncReadLine {
    Line(Vec<u8>),
    Eof,
    TooLarge,
    Error,
}

impl<R: AsyncRead + Unpin> AsyncLineReader<R> {
    fn new(reader: R) -> Self {
        Self {
            reader,
            buf: Vec::with_capacity(4096),
        }
    }

    async fn read_line(&mut self) -> AsyncReadLine {
        loop {
            if let Some(pos) = self.buf.iter().position(|b| *b == b'\n') {
                let mut line = self.buf.drain(..=pos).collect::<Vec<u8>>();
                if line.last() == Some(&b'\n') {
                    line.pop();
                }
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                if line.len() > LINE_LIMIT {
                    return AsyncReadLine::TooLarge;
                }
                return AsyncReadLine::Line(line);
            }
            if self.buf.len() > LINE_LIMIT {
                return AsyncReadLine::TooLarge;
            }
            let mut chunk = [0u8; 4096];
            match self.reader.read(&mut chunk).await {
                Ok(0) => return AsyncReadLine::Eof,
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(_) => return AsyncReadLine::Error,
            }
        }
    }
}

fn encode_ndjson_line(value: &Value) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    Ok(bytes)
}

async fn serve_connection(
    stream: NamedPipeServer,
    data: PathBuf,
    hub: Arc<BridgeHub>,
    reminders: Reminders,
    wake: Wake,
    mut stopped: watch::Receiver<bool>,
) {
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = AsyncLineReader::new(read_half);

    // 1. Handshake: expect a `hello` line within HELLO_TIMEOUT.
    let hello_line = tokio::select! {
        _ = stopped.changed() => return,
        res = tokio::time::timeout(HELLO_TIMEOUT, reader.read_line()) => match res {
            Ok(AsyncReadLine::Line(line)) => line,
            _ => return,
        }
    };
    let (info, ack) = match parse_hello(&data, &hello_line) {
        HelloOutcome::Accepted { info, ack } => (info, ack),
        HelloOutcome::Rejected { ack } => {
            if let Ok(bytes) = encode_ndjson_line(&ack) {
                let _ = tokio::time::timeout(Duration::from_secs(2), write_half.write_all(&bytes))
                    .await;
                let _ = write_half.flush().await;
            }
            return;
        }
    };

    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let (close_tx, mut close_rx) = watch::channel(false);
    let write_tx = out_tx.clone();
    let write_line = Arc::new(move |bytes: &[u8]| -> Result<(), String> {
        write_tx
            .send(bytes.to_vec())
            .map_err(|_| "Custom bridge connection closed".to_owned())
    });
    let close = Arc::new(move || {
        let _ = close_tx.send(true);
    });

    let conn_id = hub.register_connection(info.clone(), write_line, close);
    match encode_ndjson_line(&ack) {
        Ok(bytes) => {
            if out_tx.send(bytes).is_err() {
                hub.unregister_connection(&info.agent_id, conn_id);
                return;
            }
        }
        Err(_) => {
            hub.unregister_connection(&info.agent_id, conn_id);
            return;
        }
    }

    // 2. Full-duplex loop: forward outbound lines and process upstream lines.
    loop {
        tokio::select! {
            _ = stopped.changed() => break,
            _ = close_rx.changed() => break,
            outbound = out_rx.recv() => {
                let Some(bytes) = outbound else { break };
                let written = tokio::time::timeout(Duration::from_secs(5), async {
                    write_half.write_all(&bytes).await?;
                    write_half.flush().await
                }).await;
                if !matches!(written, Ok(Ok(()))) {
                    break;
                }
            }
            inbound = reader.read_line() => {
                match inbound {
                    AsyncReadLine::Line(line) => {
                        handle_upstream_message(&data, &hub, conn_id, &info.agent_id, &line, &reminders, &wake);
                    }
                    AsyncReadLine::Eof | AsyncReadLine::TooLarge | AsyncReadLine::Error => break,
                }
            }
        }
    }

    hub.unregister_connection(&info.agent_id, conn_id);
}

async fn connect_pipe(name: &str, timeout: Duration) -> Result<NamedPipeClient, String> {
    let deadline = Instant::now() + timeout;
    loop {
        match ClientOptions::new().open(name) {
            Ok(client) => return Ok(client),
            Err(error)
                if error.raw_os_error()
                    == Some(windows_sys::Win32::Foundation::ERROR_PIPE_BUSY as i32)
                    && Instant::now() < deadline =>
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(_) => return Err("Agent HUD is not running".into()),
        }
    }
}

fn write_native_frame(bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > LINE_LIMIT {
        return Ok(());
    }
    let mut out = io::stdout().lock();
    out.write_all(&(bytes.len() as u32).to_ne_bytes())?;
    out.write_all(bytes)?;
    out.flush()
}

/// Full-duplex Chrome Native Messaging stdio relay on Windows:
/// 4-byte little-endian length-prefixed JSON on stdin/stdout <-> Named Pipe NDJSON.
pub fn relay_stdio(data: &Path) -> i32 {
    let Ok(name) = pipe_name(data) else {
        let err = serde_json::to_vec(
            &json!({"type":"hello_ack","ok":false,"error":"Custom bridge pipe unavailable"}),
        )
        .unwrap_or_default();
        let _ = write_native_frame(&err);
        return 0;
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return 0;
    };
    runtime.block_on(async move {
        let client = match connect_pipe(&name, Duration::from_secs(2)).await {
            Ok(client) => client,
            Err(error) => {
                let err = serde_json::to_vec(&json!({
                    "type": "hello_ack",
                    "ok": false,
                    "error": error,
                }))
                .unwrap_or_default();
                let _ = write_native_frame(&err);
                return;
            }
        };
        let (pipe_read, mut pipe_write) = tokio::io::split(client);
        let (stdin_tx, mut stdin_rx) = mpsc::unbounded_channel::<Vec<u8>>();

        // Blocking stdin reader thread -> NDJSON lines sent to pipe_write
        std::thread::spawn(move || {
            let mut stdin = io::stdin().lock();
            loop {
                let mut len_buf = [0u8; 4];
                if stdin.read_exact(&mut len_buf).is_err() {
                    break;
                }
                let len = u32::from_ne_bytes(len_buf) as usize;
                if len == 0 || len > LINE_LIMIT {
                    break;
                }
                let mut body = vec![0u8; len];
                if stdin.read_exact(&mut body).is_err() {
                    break;
                }
                let Ok(value) = serde_json::from_slice::<Value>(&body) else {
                    continue;
                };
                let Ok(mut line) = serde_json::to_vec(&value) else {
                    continue;
                };
                line.push(b'\n');
                if stdin_tx.send(line).is_err() {
                    break;
                }
            }
        });

        let mut reader = AsyncLineReader::new(pipe_read);
        loop {
            tokio::select! {
                outbound = stdin_rx.recv() => {
                    let Some(line) = outbound else { break };
                    if pipe_write.write_all(&line).await.is_err() || pipe_write.flush().await.is_err() {
                        break;
                    }
                }
                inbound = reader.read_line() => {
                    match inbound {
                        AsyncReadLine::Line(line) => {
                            if line.iter().all(|b| b.is_ascii_whitespace()) {
                                continue;
                            }
                            if write_native_frame(&line).is_err() {
                                break;
                            }
                        }
                        AsyncReadLine::Eof | AsyncReadLine::TooLarge | AsyncReadLine::Error => break,
                    }
                }
            }
        }
    });
    0
}
