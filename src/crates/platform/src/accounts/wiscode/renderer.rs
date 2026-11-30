//! Shared narrow transport for the signed, already running WisCode renderer.
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;
use reqwest::blocking::Client;
use reqwest::{StatusCode, Url};
use serde_json::{json, Value};
use std::{
    io::Read,
    net::{Ipv4Addr, SocketAddr, TcpStream},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tungstenite::{protocol::WebSocketConfig, Message};

const APP: &str = "/Applications/WisCode.app";
const EXECUTABLE: &str = "/Applications/WisCode.app/Contents/MacOS/WisCode";
pub(super) const RENDERER: &str =
    "/Applications/WisCode.app/Contents/Resources/app.asar/out/renderer/index.html";
const ID: &str = "com.qihoo.coding.wiscode";
const SIGNATURE: &str = "-R=anchor apple generic and identifier \"com.qihoo.coding.wiscode\" and certificate leaf[subject.OU] = \"WS299J65H4\"";
const IO_LIMIT: usize = 65_536;

pub(super) fn remaining(deadline: Instant) -> Option<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|t| !t.is_zero())
}

/// Only the user's canonical application, not a process identified by name.
pub(super) fn main_process() -> Option<i32> {
    let applications =
        NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(ID));
    let app = applications
        .firstObject()
        .filter(|_| applications.len() == 1)?;
    let bundle = app.bundleURL()?.path()?.to_string();
    let executable = app.executableURL()?.path()?.to_string();
    // SAFETY: `processIdentifier` on NSRunningApplication returns pid_t.
    let pid: libc::pid_t = unsafe { objc2::msg_send![&*app, processIdentifier] };
    (bundle == APP && executable == EXECUTABLE && pid > 0).then_some(pid)
}

/// Execute a fixed local inspector without inheriting arbitrary commands or
/// storing diagnostic output. A timeout also covers an overfull stdout pipe.
fn inspect(path: &str, args: &[&str], deadline: Instant) -> Option<Vec<u8>> {
    let mut child = Command::new(path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    while remaining(deadline).is_some() {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let mut bytes = Vec::new();
                child
                    .stdout
                    .take()?
                    .take((IO_LIMIT + 1) as u64)
                    .read_to_end(&mut bytes)
                    .ok()?;
                return (bytes.len() <= IO_LIMIT).then_some(bytes);
            }
            Ok(Some(_)) | Err(_) => break,
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn loopback_ports(pid: i32, deadline: Instant) -> Option<Vec<u16>> {
    let pid = pid.to_string();
    let bytes = inspect(
        "/usr/sbin/lsof",
        &["-nP", "-a", "-p", &pid, "-iTCP", "-sTCP:LISTEN", "-Fn"],
        deadline,
    )?;
    let listing = std::str::from_utf8(&bytes).ok()?;
    let mut ports = listing
        .lines()
        .filter_map(|line| line.strip_prefix("n127.0.0.1:"))
        .filter_map(|port| port.parse::<u16>().ok().filter(|p| *p != 0))
        .collect::<Vec<_>>();
    ports.sort_unstable();
    ports.dedup();
    (ports.len() <= 8).then_some(ports)
}

pub(super) fn target_socket(page: &Value, port: u16) -> Option<Url> {
    if page["type"] != "page" {
        return None;
    }
    let mut location = Url::parse(page["url"].as_str()?).ok()?;
    location.set_fragment(None);
    if location != Url::from_file_path(RENDERER).ok()? {
        return None;
    }
    let page_id = page["id"].as_str()?;
    if page_id.len() != 32 || !page_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let socket = Url::parse(page["webSocketDebuggerUrl"].as_str()?).ok()?;
    (socket.scheme() == "ws"
        && socket.host_str() == Some("127.0.0.1")
        && socket.port() == Some(port)
        && socket.username().is_empty()
        && socket.password().is_none()
        && socket.query().is_none()
        && socket.fragment().is_none()
        && socket.path().strip_prefix("/devtools/page/") == Some(page_id))
    .then_some(socket)
}

pub(super) fn target_sockets(pages: Value, port: u16) -> Option<Vec<Url>> {
    let targets = pages
        .as_array()?
        .iter()
        .filter_map(|page| target_socket(page, port))
        .take(9)
        .collect::<Vec<_>>();
    (targets.len() <= 8).then_some(targets)
}

pub(super) struct Renderer {
    pub(super) pid: i32,
    pub(super) ports: Vec<u16>,
    pub(super) http: Client,
}

impl Renderer {
    pub(super) fn verified() -> Option<Self> {
        let pid = main_process()?;
        inspect(
            "/usr/bin/codesign",
            &["--verify", "--strict", SIGNATURE, APP],
            Instant::now() + Duration::from_secs(4),
        )?;
        if main_process() != Some(pid) {
            return None;
        }
        let ports = loopback_ports(pid, Instant::now() + Duration::from_secs(2))?;
        let http = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_millis(300))
            .build()
            .ok()?;
        Some(Self { pid, ports, http })
    }

    pub(super) fn still_owns(&self, port: u16, deadline: Instant) -> bool {
        main_process() == Some(self.pid)
            && loopback_ports(self.pid, deadline).is_some_and(|ports| ports.contains(&port))
    }
}

pub(super) fn inventory(http: &Client, port: u16, deadline: Instant) -> Option<Value> {
    let reply = http
        .get(format!("http://127.0.0.1:{port}/json/list"))
        .timeout(remaining(deadline)?.min(Duration::from_millis(350)))
        .send()
        .ok()?;
    if reply.status() != StatusCode::OK {
        return None;
    }
    let mut bytes = Vec::new();
    reply
        .take((IO_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= IO_LIMIT)
        .then(|| serde_json::from_slice(&bytes).ok())
        .flatten()
}

pub(super) fn evaluate(
    target: &Url,
    port: u16,
    deadline: Instant,
    expression: &str,
    await_promise: bool,
) -> Option<Value> {
    let wait = remaining(deadline)?.min(Duration::from_millis(650));
    let stream =
        TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), wait).ok()?;
    stream.set_read_timeout(Some(wait)).ok()?;
    stream.set_write_timeout(Some(wait)).ok()?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(IO_LIMIT))
        .max_frame_size(Some(IO_LIMIT))
        .read_buffer_size(8_192)
        .write_buffer_size(8_192);
    let (mut socket, _) =
        tungstenite::client::client_with_config(target.as_str(), stream, Some(config)).ok()?;
    socket
        .send(Message::Text(
            json!({
                "id": 1, "method": "Runtime.evaluate",
                "params": {"expression": expression, "returnByValue": true, "userGesture": false, "awaitPromise": await_promise}
            })
            .to_string()
            .into(),
        ))
        .ok()?;
    for _ in 0..12 {
        socket
            .get_mut()
            .set_read_timeout(Some(remaining(deadline)?.min(wait)))
            .ok()?;
        let message = socket.read().ok()?;
        let Message::Text(message) = message else {
            continue;
        };
        let result: Value = serde_json::from_str(message.as_str()).ok()?;
        if result["id"] == 1 {
            return result.get("result")?.get("result")?.get("value").cloned();
        }
    }
    None
}
