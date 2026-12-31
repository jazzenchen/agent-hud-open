use super::{
    handle_upstream_message, parse_hello, socket_path, BridgeHub, HelloOutcome, HELLO_TIMEOUT,
    LINE_LIMIT, MAX_CONNECTIONS,
};
use crate::hooks::{reminders::Reminders, Wake};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{Read, Write},
    net::Shutdown,
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, PoisonError,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

const READ_POLL: Duration = Duration::from_millis(200);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

fn identity(path: &Path) -> Option<(u64, u64)> {
    fs::symlink_metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

pub struct Server {
    path: PathBuf,
    owned: (u64, u64),
    running: Arc<AtomicBool>,
    hub: Arc<BridgeHub>,
    wake: UnixStream,
    worker: Option<JoinHandle<()>>,
    _lock: File,
}

impl Server {
    pub(in crate::hooks) fn start(
        data: &Path,
        hub: Arc<BridgeHub>,
        reminders: Reminders,
        wake: Wake,
    ) -> Result<Self, String> {
        hub.ensure_data_dir(data);
        let path = socket_path(data);
        crate::os::private_directory(path.parent().ok_or("Custom bridge directory unavailable")?)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path.with_extension("lock"))
            .map_err(|_| "Custom bridge lock unavailable")?;
        if lock
            .metadata()
            .map_err(|_| "Custom bridge lock unavailable")?
            .uid()
            != unsafe { libc::getuid() }
        {
            return Err("Custom bridge lock belongs to another user".into());
        }
        lock.try_lock()
            .map_err(|_| "Another application owns the Custom Agent Bridge channel")?;
        if let Ok(metadata) = fs::symlink_metadata(&path) {
            if !metadata.file_type().is_socket() || metadata.uid() != unsafe { libc::getuid() } {
                return Err("Custom bridge socket path is occupied by another file".into());
            }
            fs::remove_file(&path).map_err(|_| "Stale custom bridge socket unavailable")?;
        }
        let listener = UnixListener::bind(&path).map_err(|error| {
            format!(
                "Custom bridge socket could not open: {error} (check permissions and the Unix socket path length)"
            )
        })?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|_| "Custom bridge socket permissions unavailable")?;
        let owned = identity(&path).ok_or("Custom bridge socket unavailable")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Custom bridge socket unavailable")?;
        let (signal, signal_reader) =
            UnixStream::pair().map_err(|_| "Custom bridge shutdown channel unavailable")?;
        let running = Arc::new(AtomicBool::new(true));
        let alive = running.clone();
        let data = data.to_path_buf();
        let worker_hub = Arc::clone(&hub);
        let worker = std::thread::Builder::new()
            .name("agenthud-custom-bridge".into())
            .spawn(move || {
                let active = Arc::new(AtomicUsize::new(0));
                let mut workers: Vec<JoinHandle<()>> = Vec::new();
                while alive.load(Ordering::Acquire) {
                    let mut descriptors = [
                        libc::pollfd {
                            fd: listener.as_raw_fd(),
                            events: libc::POLLIN,
                            revents: 0,
                        },
                        libc::pollfd {
                            fd: signal_reader.as_raw_fd(),
                            events: libc::POLLIN,
                            revents: 0,
                        },
                    ];
                    let ready = unsafe { libc::poll(descriptors.as_mut_ptr(), 2, -1) };
                    if ready < 0 {
                        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
                        {
                            continue;
                        }
                        break;
                    }
                    if descriptors[1].revents != 0 || !alive.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok((stream, _)) = listener.accept() else {
                        continue;
                    };
                    if active.load(Ordering::Acquire) >= MAX_CONNECTIONS {
                        let _ = stream.shutdown(Shutdown::Both);
                        continue;
                    }
                    workers.retain(|worker| !worker.is_finished());
                    let data = data.clone();
                    let hub = Arc::clone(&worker_hub);
                    let reminders = reminders.clone();
                    let wake = wake.clone();
                    let alive = alive.clone();
                    let count = active.clone();
                    count.fetch_add(1, Ordering::AcqRel);
                    let count_on_error = count.clone();
                    match std::thread::Builder::new()
                        .name("agenthud-bridge-conn".into())
                        .spawn(move || {
                            serve_connection(stream, &data, hub, reminders, wake, &alive);
                            count.fetch_sub(1, Ordering::AcqRel);
                        }) {
                        Ok(worker) => workers.push(worker),
                        Err(_) => {
                            count_on_error.fetch_sub(1, Ordering::AcqRel);
                        }
                    }
                }
                alive.store(false, Ordering::Release);
                worker_hub.disconnect_all();
                for worker in workers {
                    let _ = worker.join();
                }
            })
            .map_err(|_| "Custom bridge worker could not start")?;
        Ok(Self {
            path,
            owned,
            running,
            hub,
            wake: signal,
            worker: Some(worker),
            _lock: lock,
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
        let _ = self.wake.write_all(&[1]);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if identity(&self.path) == Some(self.owned) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

struct LineReader {
    stream: UnixStream,
    buf: Vec<u8>,
}

enum ReadLine {
    Line(Vec<u8>),
    Eof,
    Timeout,
    TooLarge,
    Error,
}

impl LineReader {
    fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            buf: Vec::with_capacity(4096),
        }
    }

    fn read_line(&mut self, running: &AtomicBool, deadline: Option<Instant>) -> ReadLine {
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
                    return ReadLine::TooLarge;
                }
                return ReadLine::Line(line);
            }
            if self.buf.len() > LINE_LIMIT {
                return ReadLine::TooLarge;
            }
            if !running.load(Ordering::Acquire) {
                return ReadLine::Eof;
            }
            let timeout = match deadline {
                Some(dl) => {
                    let left = dl.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return ReadLine::Timeout;
                    }
                    left.min(READ_POLL)
                }
                None => READ_POLL,
            };
            if self.stream.set_read_timeout(Some(timeout)).is_err() {
                return ReadLine::Error;
            }
            let mut chunk = [0u8; 4096];
            match self.stream.read(&mut chunk) {
                Ok(0) => return ReadLine::Eof,
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock
                            | std::io::ErrorKind::TimedOut
                            | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(_) => return ReadLine::Error,
            }
        }
    }
}

fn write_ndjson(writer: &Mutex<UnixStream>, value: &Value) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    let mut stream = writer.lock().unwrap_or_else(PoisonError::into_inner);
    stream
        .write_all(&bytes)
        .and_then(|_| stream.flush())
        .map_err(|e| e.to_string())
}

fn serve_connection(
    stream: UnixStream,
    data: &Path,
    hub: Arc<BridgeHub>,
    reminders: Reminders,
    wake: Wake,
    running: &AtomicBool,
) {
    if stream.set_nonblocking(false).is_err() {
        return;
    }
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let Ok(writer_stream) = stream.try_clone() else {
        return;
    };
    let writer = Arc::new(Mutex::new(writer_stream));
    let mut reader = LineReader::new(stream);

    // 1. Handshake: expect a `hello` line within HELLO_TIMEOUT.
    let hello_line = match reader.read_line(running, Some(Instant::now() + HELLO_TIMEOUT)) {
        ReadLine::Line(line) => line,
        _ => return,
    };
    let (info, ack) = match parse_hello(data, &hello_line) {
        HelloOutcome::Accepted { info, ack } => (info, ack),
        HelloOutcome::Rejected { ack } => {
            let _ = write_ndjson(&writer, &ack);
            return;
        }
    };

    let write_handle = Arc::clone(&writer);
    let write_line = Arc::new(move |bytes: &[u8]| -> Result<(), String> {
        let mut s = write_handle.lock().unwrap_or_else(PoisonError::into_inner);
        s.write_all(bytes)
            .and_then(|_| s.flush())
            .map_err(|e| e.to_string())
    });
    let close_handle = Arc::clone(&writer);
    let close = Arc::new(move || {
        let s = close_handle.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = s.shutdown(Shutdown::Both);
    });

    let conn_id = hub.register_connection(info.clone(), write_line, close);
    if write_ndjson(&writer, &ack).is_err() {
        hub.unregister_connection(&info.agent_id, conn_id);
        return;
    }

    // 2. Main upstream message loop.
    loop {
        let line = match reader.read_line(running, None) {
            ReadLine::Line(line) => line,
            ReadLine::Timeout => continue,
            ReadLine::Eof | ReadLine::TooLarge | ReadLine::Error => break,
        };
        handle_upstream_message(
            data,
            &hub,
            conn_id,
            &info.agent_id,
            &line,
            &reminders,
            &wake,
        );
    }

    hub.unregister_connection(&info.agent_id, conn_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::custom;
    use crate::hooks::custom_bridge::BridgeCommand;
    use serde_json::json;
    use std::io::{BufRead, BufReader};
    use std::sync::atomic::AtomicUsize;

    fn register_custom_agent(data: &Path, id: &str, name: &str) {
        fs::create_dir_all(data).unwrap();
        let path = data.join("custom-agents.json");
        let mut map: serde_json::Map<String, Value> = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        map.insert(id.into(), json!(name));
        fs::write(&path, serde_json::to_vec(&map).unwrap()).unwrap();
    }

    fn send_line(stream: &mut UnixStream, value: &Value) {
        let mut bytes = serde_json::to_vec(value).unwrap();
        bytes.push(b'\n');
        stream.write_all(&bytes).unwrap();
        stream.flush().unwrap();
    }

    fn recv_line(reader: &mut BufReader<UnixStream>) -> Value {
        let mut line = String::new();
        let n = reader.read_line(&mut line).unwrap();
        assert!(n > 0, "unexpected EOF from bridge server");
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn discovers_unregistered_custom_agent_and_enables_live() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let hub = BridgeHub::with_data(data.clone());
        let reminders = Reminders::default();
        let _server =
            Server::start(&data, Arc::clone(&hub), reminders.clone(), Arc::new(|| {})).unwrap();

        // Invalid agent_id is still rejected outright
        let mut bad = UnixStream::connect(socket_path(&data)).unwrap();
        bad.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut bad_reader = BufReader::new(bad.try_clone().unwrap());
        send_line(
            &mut bad,
            &json!({"type":"hello","agent_id":"codex","name":"Fake","version":1}),
        );
        let bad_ack = recv_line(&mut bad_reader);
        assert_eq!(bad_ack["type"], "hello_ack");
        assert_eq!(bad_ack["ok"], false);

        // Valid unregistered custom-* agent is accepted as discovered (enabled: false)
        let mut client = UnixStream::connect(socket_path(&data)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut reader = BufReader::new(client.try_clone().unwrap());
        send_line(
            &mut client,
            &json!({
                "type": "hello",
                "agent_id": "custom-unregistered",
                "name": "Discovered Agent",
                "browser": "Chrome",
                "extension_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "version": 1,
                "capabilities": { "send": true, "quota": true }
            }),
        );
        let ack = recv_line(&mut reader);
        assert_eq!(ack["type"], "hello_ack");
        assert_eq!(ack["ok"], true);
        assert_eq!(ack["enabled"], false);
        assert!(hub.is_socket_connected("custom-unregistered"));
        assert!(!hub.is_connected("custom-unregistered"));
        let bridges = hub.bridges();
        assert_eq!(bridges.len(), 1);
        assert_eq!(bridges[0].agent_id, "custom-unregistered");
        assert_eq!(bridges[0].browser.as_deref(), Some("Chrome"));
        assert!(bridges[0].connected);
        assert!(!bridges[0].enabled);

        // Events & quotas are ignored while disabled
        send_line(
            &mut client,
            &json!({
                "type": "event",
                "event": {"type": "session.created", "session_id": "s1"}
            }),
        );
        send_line(
            &mut client,
            &json!({
                "type": "quota",
                "provider": "demo",
                "quota": {"remaining": 50}
            }),
        );
        std::thread::sleep(Duration::from_millis(50));
        assert!(reminders.reports.lock().unwrap().is_empty());
        assert!(hub.quota_for("custom-unregistered").is_none());

        // Enable in custom-agents.json without reconnecting -> takes effect immediately!
        register_custom_agent(&data, "custom-unregistered", "Discovered Agent");
        hub.notify_registration_changed(Some("custom-unregistered"));
        let status_msg = recv_line(&mut reader);
        assert_eq!(status_msg["type"], "status");
        assert_eq!(status_msg["enabled"], true);
        assert!(hub.is_connected("custom-unregistered"));

        send_line(
            &mut client,
            &json!({
                "type": "event",
                "event": {"type": "session.created", "session_id": "s2"}
            }),
        );
        let got_event = (0..100).any(|_| {
            if !reminders.reports.lock().unwrap().is_empty() {
                true
            } else {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        });
        assert!(got_event);
    }

    #[test]
    fn full_bidirectional_bridge_lifecycle() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        register_custom_agent(&data, "custom-muse", "Muse");
        assert_eq!(
            custom::registered(&data, "custom-muse").as_deref(),
            Some("Muse")
        );

        let hub = BridgeHub::new();
        let reminders = Reminders::default();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_cb = Arc::clone(&wakes);
        let _server = Server::start(
            &data,
            Arc::clone(&hub),
            reminders.clone(),
            Arc::new(move || {
                wakes_cb.fetch_add(1, Ordering::AcqRel);
            }),
        )
        .unwrap();

        let mut client = UnixStream::connect(socket_path(&data)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(client.try_clone().unwrap());

        // 1. Hello handshake
        send_line(
            &mut client,
            &json!({
                "type": "hello",
                "agent_id": "custom-muse",
                "name": "Muse",
                "version": 1,
                "capabilities": {
                    "send": true,
                    "start": true,
                    "interrupt": true,
                    "focus": true,
                    "quota": true
                }
            }),
        );
        let ack = recv_line(&mut reader);
        assert_eq!(ack["type"], "hello_ack");
        assert_eq!(ack["ok"], true);
        assert_eq!(ack["agent_id"], "custom-muse");
        assert!(hub.is_connected("custom-muse"));

        // 2. Upstream session.created event -> standard custom::receive pipeline
        send_line(
            &mut client,
            &json!({
                "type": "event",
                "event": {
                    "type": "session.created",
                    "session_id": "conv-42",
                    "title": "Muse Brainstorm"
                }
            }),
        );
        let report = (0..100)
            .find_map(|_| {
                let list = reminders.reports.lock().unwrap();
                if list.is_empty() {
                    drop(list);
                    std::thread::sleep(Duration::from_millis(10));
                    None
                } else {
                    Some(list[0].clone())
                }
            })
            .expect("expected session.created report");
        assert_eq!(report.source, "custom-muse");
        assert_eq!(report.session_id, "custom-muse:conv-42");
        assert_eq!(report.data["outcome"], "created");
        assert_eq!(report.data["title"], "Muse Brainstorm");
        assert!(wakes.load(Ordering::Acquire) >= 1);

        // 3. Upstream quota report
        send_line(
            &mut client,
            &json!({
                "type": "quota",
                "provider": "muse",
                "quota": { "remaining": 85, "limit": 100 }
            }),
        );
        let quota = (0..100)
            .find_map(|_| {
                hub.quota_for("custom-muse").or_else(|| {
                    std::thread::sleep(Duration::from_millis(10));
                    None
                })
            })
            .expect("expected quota report");
        assert_eq!(quota.provider, "muse");
        assert_eq!(quota.quota["remaining"], 85);

        // 4. Downstream send_message command -> client replies with command_result
        let hub_sender = Arc::clone(&hub);
        let cmd_thread = std::thread::spawn(move || {
            hub_sender.send_command(
                "custom-muse",
                BridgeCommand {
                    action: "send_message".into(),
                    session_id: Some("conv-42".into()),
                    text: Some("Hello from Agent HUD".into()),
                    ..Default::default()
                },
                Duration::from_secs(5),
            )
        });

        let cmd = recv_line(&mut reader);
        assert_eq!(cmd["type"], "command");
        assert_eq!(cmd["action"], "send_message");
        assert_eq!(cmd["session_id"], "conv-42");
        assert_eq!(cmd["text"], "Hello from Agent HUD");
        let cmd_id = cmd["id"].as_str().unwrap().to_owned();

        send_line(
            &mut client,
            &json!({
                "type": "command_result",
                "id": cmd_id,
                "ok": true,
                "session_id": "conv-42"
            }),
        );

        let result = cmd_thread.join().unwrap().unwrap();
        assert_eq!(result.id, cmd_id);
        assert!(result.ok);
        assert_eq!(result.session_id.as_deref(), Some("conv-42"));
        assert!(result.error.is_none());

        // 5. Disconnect cleans up registry
        drop(reader);
        drop(client);
        let disconnected = (0..100).any(|_| {
            if !hub.is_connected("custom-muse") {
                true
            } else {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        });
        assert!(disconnected);
    }

    #[test]
    fn prunes_stale_disconnected_disabled_entry_when_extension_renames() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let hub = BridgeHub::with_data(data.clone());
        let reminders = Reminders::default();
        let _server = Server::start(&data, Arc::clone(&hub), reminders, Arc::new(|| {})).unwrap();
        let ext_id = "gmhcfccihngfkpdeacamkohmhlffgjpc";

        // 1. Old name connects (not enabled), then disconnects
        {
            let mut old = UnixStream::connect(socket_path(&data)).unwrap();
            old.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut reader = BufReader::new(old.try_clone().unwrap());
            send_line(
                &mut old,
                &json!({
                    "type": "hello",
                    "agent_id": "custom-old",
                    "name": "Old Name",
                    "extension_id": ext_id,
                    "version": 1
                }),
            );
            assert_eq!(recv_line(&mut reader)["ok"], true);
        }
        assert!((0..100).any(|_| {
            if !hub.is_socket_connected("custom-old") {
                true
            } else {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        }));
        assert_eq!(hub.bridges().len(), 1);
        assert_eq!(hub.bridges()[0].agent_id, "custom-old");

        // 2. Renamed extension connects with the same extension_id -> stale custom-old is pruned
        let mut renamed = UnixStream::connect(socket_path(&data)).unwrap();
        renamed
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut reader = BufReader::new(renamed.try_clone().unwrap());
        send_line(
            &mut renamed,
            &json!({
                "type": "hello",
                "agent_id": "custom-chatgpt",
                "name": "ChatGPT",
                "extension_id": ext_id,
                "version": 1
            }),
        );
        assert_eq!(recv_line(&mut reader)["ok"], true);
        let bridges = hub.bridges();
        assert_eq!(bridges.len(), 1);
        assert_eq!(bridges[0].agent_id, "custom-chatgpt");
        assert!(bridges[0].connected);
    }

    #[test]
    fn hud_call_routes_enabled_bridge_and_rejects_disabled_bridge() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let hub = BridgeHub::with_data(data.clone());
        hub.set_hud_call_handler(Arc::new(|agent_id, method, arguments| match method {
            "list_sessions" => Ok(json!({
                "caller": agent_id,
                "sessions": [{"id": "codex:abc", "client": "codex"}]
            })),
            "send_message" => Ok(json!({
                "caller": agent_id,
                "state": "delivered",
                "to": arguments["to"],
                "text": arguments["text"],
            })),
            other => Err(format!("unexpected {other}")),
        }));
        let reminders = Reminders::default();
        let _server = Server::start(&data, Arc::clone(&hub), reminders, Arc::new(|| {})).unwrap();

        let mut client = UnixStream::connect(socket_path(&data)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut reader = BufReader::new(client.try_clone().unwrap());

        // 1. Connect before enabling
        send_line(
            &mut client,
            &json!({
                "type": "hello",
                "agent_id": "custom-muse",
                "name": "Muse",
                "version": 1,
                "capabilities": { "send": true, "hud_call": true }
            }),
        );
        let ack = recv_line(&mut reader);
        assert_eq!(ack["ok"], true);
        assert_eq!(ack["enabled"], false);

        // 2. Disabled bridge is rejected on hud_call
        send_line(
            &mut client,
            &json!({
                "type": "hud_call",
                "id": "call_1",
                "method": "list_sessions",
                "arguments": { "scope": "recent" }
            }),
        );
        let res1 = recv_line(&mut reader);
        assert_eq!(res1["type"], "hud_result");
        assert_eq!(res1["id"], "call_1");
        assert_eq!(res1["ok"], false);
        assert_eq!(res1["error"], "Agent bridge is not enabled");

        // 3. Enable bridge without reconnecting -> hud_call succeeds
        register_custom_agent(&data, "custom-muse", "Muse");
        hub.notify_registration_changed(Some("custom-muse"));
        assert_eq!(recv_line(&mut reader)["type"], "status");

        send_line(
            &mut client,
            &json!({
                "type": "hud_call",
                "id": "call_2",
                "method": "list_sessions",
                "arguments": { "scope": "recent" }
            }),
        );
        let res2 = recv_line(&mut reader);
        assert_eq!(res2["type"], "hud_result");
        assert_eq!(res2["id"], "call_2");
        assert_eq!(res2["ok"], true);
        assert_eq!(res2["result"]["caller"], "custom-muse");
        assert_eq!(res2["result"]["sessions"][0]["id"], "codex:abc");

        send_line(
            &mut client,
            &json!({
                "type": "hud_call",
                "id": "call_3",
                "method": "send_message",
                "arguments": { "to": "codex:abc", "text": "Run tests" }
            }),
        );
        let res3 = recv_line(&mut reader);
        assert_eq!(res3["type"], "hud_result");
        assert_eq!(res3["id"], "call_3");
        assert_eq!(res3["ok"], true);
        assert_eq!(res3["result"]["state"], "delivered");
        assert_eq!(res3["result"]["to"], "codex:abc");

        // 4. Unsupported method is rejected
        send_line(
            &mut client,
            &json!({
                "type": "hud_call",
                "id": "call_4",
                "method": "delete_everything",
                "arguments": {}
            }),
        );
        let res4 = recv_line(&mut reader);
        assert_eq!(res4["type"], "hud_result");
        assert_eq!(res4["id"], "call_4");
        assert_eq!(res4["ok"], false);
    }

    #[test]
    fn multiple_concurrent_connections_share_agent_id_and_route_by_session_owner() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        register_custom_agent(&data, "custom-pi-example", "Pi Example Agent");

        let hub = BridgeHub::with_data(data.clone());
        let reminders = Reminders::default();
        let _server = Server::start(&data, Arc::clone(&hub), reminders, Arc::new(|| {})).unwrap();

        let connect = || {
            let mut client = UnixStream::connect(socket_path(&data)).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(client.try_clone().unwrap());
            send_line(
                &mut client,
                &json!({
                    "type": "hello",
                    "agent_id": "custom-pi-example",
                    "name": "Pi Example Agent",
                    "version": 1,
                    "capabilities": { "send": true, "start": true }
                }),
            );
            let ack = recv_line(&mut reader);
            assert_eq!(ack["ok"], true);
            assert_eq!(ack["enabled"], true);
            (client, reader)
        };

        // Connect two concurrent clients with the exact same agent_id.
        let (mut client_a, mut reader_a) = connect();
        let (mut client_b, mut reader_b) = connect();

        // Client A reports session-a; Client B reports session-b. Neither is kicked.
        send_line(
            &mut client_a,
            &json!({
                "type": "event",
                "event": { "type": "session.created", "session_id": "session-a", "title": "A" }
            }),
        );
        send_line(
            &mut client_b,
            &json!({
                "type": "event",
                "event": { "type": "session.created", "session_id": "session-b", "title": "B" }
            }),
        );
        std::thread::sleep(Duration::from_millis(50));

        // Outbound command to session-a routes strictly to Client A.
        let hub_a = Arc::clone(&hub);
        let thread_a = std::thread::spawn(move || {
            hub_a
                .send_command(
                    "custom-pi-example",
                    BridgeCommand {
                        action: "send_message".into(),
                        session_id: Some("session-a".into()),
                        text: Some("hello A".into()),
                        ..Default::default()
                    },
                    Duration::from_secs(3),
                )
                .unwrap()
        });
        let cmd_a = recv_line(&mut reader_a);
        assert_eq!(cmd_a["session_id"], "session-a");
        assert_eq!(cmd_a["text"], "hello A");
        send_line(
            &mut client_a,
            &json!({
                "type": "command_result",
                "id": cmd_a["id"],
                "ok": true,
                "session_id": "session-a",
                "reply": "from A"
            }),
        );
        assert_eq!(thread_a.join().unwrap().reply.as_deref(), Some("from A"));

        // Outbound command to session-b routes strictly to Client B.
        let hub_b = Arc::clone(&hub);
        let thread_b = std::thread::spawn(move || {
            hub_b
                .send_command(
                    "custom-pi-example",
                    BridgeCommand {
                        action: "send_message".into(),
                        session_id: Some("session-b".into()),
                        text: Some("hello B".into()),
                        ..Default::default()
                    },
                    Duration::from_secs(3),
                )
                .unwrap()
        });
        let cmd_b = recv_line(&mut reader_b);
        assert_eq!(cmd_b["session_id"], "session-b");
        assert_eq!(cmd_b["text"], "hello B");
        send_line(
            &mut client_b,
            &json!({
                "type": "command_result",
                "id": cmd_b["id"],
                "ok": true,
                "session_id": "session-b",
                "reply": "from B"
            }),
        );
        assert_eq!(thread_b.join().unwrap().reply.as_deref(), Some("from B"));

        // Closing Client A leaves Client B connected!
        drop(reader_a);
        drop(client_a);
        std::thread::sleep(Duration::from_millis(50));
        assert!(hub.is_connected("custom-pi-example"));
    }
}
