//! Bidirectional, port-free Custom Agent Bridge (NDJSON over Unix domain socket
//! on macOS/Linux; stub on Windows). External bridge processes (e.g. Chrome
//! extension Native Messaging hosts) connect to `<data_dir>/custom-bridge.sock`,
//! identify themselves with a valid `custom-<slug>` ID, stream upstream standard
//! events and quota updates (once enabled in `custom-agents.json`), and execute
//! downstream commands (`send_message`, `start_session`, `interrupt`, `focus`,
//! `sync_quota`).
use crate::hooks::{custom, now_ms};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError},
        Arc, Condvar, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

pub mod plugins;
pub use plugins::{LocalAgentManager, LocalAgentStatus};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::Server;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{pipe_name, relay_stdio, Server};

pub const PROTOCOL_VERSION: u32 = 1;
pub const LINE_LIMIT: usize = 1024 * 1024;
pub const DEFAULT_COMMAND_TIMEOUT: Duration = Duration::from_secs(15);
pub const REPLY_TIMEOUT_MS: u64 = 180_000;
pub const REPLY_COMMAND_TIMEOUT: Duration = Duration::from_secs(185);
pub const INLINE_REPLY_WAIT: Duration = Duration::from_secs(25);
const MAX_COMMAND_RECORDS: usize = 200;
const RECORD_RETENTION_MS: i64 = 3_600_000;
pub(super) const MAX_CONNECTIONS: usize = 32;
pub(super) const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// Socket path for the Custom Agent Bridge: `<agent-hud-data-dir>/custom-bridge.sock`.
pub fn socket_path(data: &Path) -> PathBuf {
    data.join("custom-bridge.sock")
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Capabilities {
    #[serde(default)]
    pub send: bool,
    #[serde(default)]
    pub start: bool,
    #[serde(default)]
    pub interrupt: bool,
    #[serde(default)]
    pub focus: bool,
    #[serde(default)]
    pub quota: bool,
    #[serde(default)]
    pub hud_call: bool,
    #[serde(default)]
    pub files: bool,
    #[serde(default)]
    pub downloads: bool,
}

impl Capabilities {
    pub fn supports(&self, action: &str) -> bool {
        match action {
            "send_message" => self.send,
            "start_session" => self.start,
            "interrupt" => self.interrupt,
            "focus" => self.focus,
            "sync_quota" => self.quota,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentInfo {
    pub agent_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_id: Option<String>,
    pub version: u32,
    pub capabilities: Capabilities,
    pub connected_at_ms: i64,
    pub last_seen_at_ms: i64,
}

/// UI-facing bridge status row returned by `native_request("custom_bridge", {"action":"status"})`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStatus {
    pub agent_id: String,
    pub name: String,
    pub icon: Option<String>,
    pub browser: Option<String>,
    pub extension_id: Option<String>,
    pub version: u32,
    pub capabilities: Capabilities,
    pub connected: bool,
    pub enabled: bool,
    pub last_seen_at: i64,
}

pub const MAX_ATTACHMENTS: usize = 4;
pub const MAX_ATTACHMENT_BYTES: usize = 600 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BridgeAttachment {
    pub name: String,
    pub mime: String,
    pub base64: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadedFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// Reads up to 4 local files (max 600 KiB total raw bytes) and base64-encodes
/// them for NDJSON transport over `custom-bridge`.
pub fn load_attachments(paths: &[String]) -> Result<Vec<BridgeAttachment>, String> {
    if paths.len() > MAX_ATTACHMENTS {
        return Err(format!(
            "Too many attachments ({}; maximum is {MAX_ATTACHMENTS})",
            paths.len()
        ));
    }
    let mut attachments = Vec::with_capacity(paths.len());
    let mut total_bytes: usize = 0;
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Attachment path cannot be empty".into());
        }
        let path = Path::new(trimmed);
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Attachment '{trimmed}' is not readable: {e}"))?;
        if !meta.is_file() {
            return Err(format!("Attachment '{trimmed}' is not a regular file"));
        }
        let file_len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
        if total_bytes.saturating_add(file_len) > MAX_ATTACHMENT_BYTES {
            return Err(format!(
                "Attachments exceed the {} KiB total size limit",
                MAX_ATTACHMENT_BYTES / 1024
            ));
        }
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Failed to read attachment '{trimmed}': {e}"))?;
        total_bytes = total_bytes.saturating_add(bytes.len());
        if total_bytes > MAX_ATTACHMENT_BYTES {
            return Err(format!(
                "Attachments exceed the {} KiB total size limit",
                MAX_ATTACHMENT_BYTES / 1024
            ));
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("attachment")
            .to_owned();
        let mime = infer_mime(path).to_owned();
        let base64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        attachments.push(BridgeAttachment { name, mime, base64 });
    }
    Ok(attachments)
}

fn infer_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("pdf") => "application/pdf",
        Some("txt") => "text/plain",
        Some("md") => "text/markdown",
        Some("json") => "application/json",
        Some("csv") => "text/csv",
        Some("html") => "text/html",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BridgeCommand {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub require_reply: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<BridgeAttachment>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandResult {
    pub id: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<DownloadedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CommandRecord {
    pub id: String,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub from: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub require_reply: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<DownloadedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuotaReport {
    pub agent_id: String,
    pub provider: String,
    pub quota: Value,
    pub received_at: i64,
}

type LineWriter = Arc<dyn Fn(&[u8]) -> Result<(), String> + Send + Sync>;
type Closer = Arc<dyn Fn() + Send + Sync>;
type ChangeCallback = Arc<dyn Fn() + Send + Sync>;
pub type HudCallHandler = Arc<dyn Fn(&str, &str, Value) -> Result<Value, String> + Send + Sync>;

pub const HUD_CALL_METHODS: &[&str] = &[
    "list_sessions",
    "send_message",
    "start_session",
    "get_message",
    "list_models",
];

struct Connection {
    conn_id: u64,
    info: AgentInfo,
    write_line: LineWriter,
    close: Closer,
}

struct PendingCommand {
    conn_id: u64,
    tx: mpsc::Sender<CommandResult>,
}

/// Shared registry of discovered/active custom bridge connections, session
/// ownership, pending outbound commands, and latest quota reports.
#[derive(Default)]
pub struct BridgeHub {
    data: Mutex<Option<PathBuf>>,
    next_conn_id: AtomicU64,
    connections: Mutex<BTreeMap<String, Vec<Arc<Connection>>>>,
    session_owners: Mutex<HashMap<(String, String), u64>>,
    discovered: Mutex<BTreeMap<String, AgentInfo>>,
    pending: Mutex<HashMap<String, PendingCommand>>,
    records: Mutex<VecDeque<CommandRecord>>,
    record_notify: Condvar,
    reply_callbacks: Mutex<HashMap<String, Arc<dyn Fn(&CommandRecord) + Send + Sync>>>,
    quotas: Mutex<BTreeMap<String, QuotaReport>>,
    on_change: Mutex<Option<ChangeCallback>>,
    hud_call_handler: Mutex<Option<HudCallHandler>>,
}

impl BridgeHub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn with_data(data: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            data: Mutex::new(Some(data)),
            ..Self::default()
        })
    }

    pub fn set_on_change(&self, cb: ChangeCallback) {
        *self.on_change.lock().unwrap_or_else(PoisonError::into_inner) = Some(cb);
    }

    pub fn set_hud_call_handler(&self, handler: HudCallHandler) {
        *self
            .hud_call_handler
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(handler);
    }

    pub(super) fn hud_call_handler(&self) -> Option<HudCallHandler> {
        self.hud_call_handler
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn write_to_connection(&self, agent_id: &str, conn_id: u64, value: &Value) {
        let writer = self
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(agent_id)
            .and_then(|list| list.iter().find(|conn| conn.conn_id == conn_id))
            .map(|conn| Arc::clone(&conn.write_line));
        let Some(write_line) = writer else {
            return;
        };
        if let Ok(mut bytes) = serde_json::to_vec(value) {
            bytes.push(b'\n');
            if bytes.len() <= LINE_LIMIT {
                let _ = write_line(&bytes);
            }
        }
    }

    fn emit_change(&self) {
        let cb = self
            .on_change
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(cb) = cb {
            cb();
        }
    }

    pub fn is_enabled(&self, agent_id: &str) -> bool {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match data {
            Some(dir) => custom::registered(&dir, agent_id).is_some(),
            None => true,
        }
    }

    /// True if at least one bridge is currently connected AND registered/enabled in `custom-agents.json`.
    pub fn is_connected(&self, agent_id: &str) -> bool {
        self.is_socket_connected(agent_id) && self.is_enabled(agent_id)
    }

    /// True if at least one bridge has an active socket connection (even if pending approval).
    pub fn is_socket_connected(&self, agent_id: &str) -> bool {
        self.connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(agent_id)
            .is_some_and(|list| !list.is_empty())
    }

    pub fn agent_info(&self, agent_id: &str) -> Option<AgentInfo> {
        if !self.is_enabled(agent_id) {
            return None;
        }
        let connections = self
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let list = connections.get(agent_id)?;
        let mut info = list.last()?.info.clone();
        for conn in list {
            info.capabilities.send |= conn.info.capabilities.send;
            info.capabilities.start |= conn.info.capabilities.start;
            info.capabilities.interrupt |= conn.info.capabilities.interrupt;
            info.capabilities.focus |= conn.info.capabilities.focus;
            info.capabilities.quota |= conn.info.capabilities.quota;
            info.capabilities.hud_call |= conn.info.capabilities.hud_call;
            info.capabilities.files |= conn.info.capabilities.files;
            info.capabilities.downloads |= conn.info.capabilities.downloads;
        }
        Some(info)
    }

    pub fn connected_agents(&self) -> Vec<AgentInfo> {
        self.connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(id, list)| !list.is_empty() && self.is_enabled(id))
            .filter_map(|(_, list)| list.last().map(|c| c.info.clone()))
            .collect()
    }

    /// All discovered bridges (connected or recently seen), with live `enabled`
    /// status computed against `custom-agents.json`.
    pub fn bridges(&self) -> Vec<BridgeStatus> {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let live: BTreeMap<String, bool> = self
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(_, list)| !list.is_empty())
            .map(|(k, _)| (k.clone(), true))
            .collect();
        let discovered = self
            .discovered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        discovered
            .into_iter()
            .map(|(agent_id, info)| {
                let connected = live.contains_key(&agent_id);
                let registered_name = data
                    .as_deref()
                    .and_then(|dir| custom::registered(dir, &agent_id));
                let registered_icon = data
                    .as_deref()
                    .and_then(|dir| custom::registered_icon(dir, &agent_id));
                let enabled = match data.as_deref() {
                    Some(_) => registered_name.is_some(),
                    None => true,
                };
                BridgeStatus {
                    agent_id,
                    name: registered_name.unwrap_or(info.name),
                    icon: info.icon.or(registered_icon),
                    browser: info.browser,
                    extension_id: info.extension_id,
                    version: info.version,
                    capabilities: info.capabilities,
                    connected,
                    enabled,
                    last_seen_at: info.last_seen_at_ms,
                }
            })
            .collect()
    }

    /// Called after `custom-agents.json` changes in Settings so all connected
    /// bridges for `agent_id` (or all agents) receive an immediate
    /// `{"type":"status","enabled":bool}` notice and UI listeners refresh
    /// without requiring a reconnect.
    pub fn notify_registration_changed(&self, agent_id: Option<&str>) {
        let targets: Vec<(String, Arc<Connection>)> = {
            let connections = self
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            match agent_id {
                Some(id) => connections
                    .get(id)
                    .map(|list| {
                        list.iter()
                            .map(|c| (id.to_owned(), Arc::clone(c)))
                            .collect()
                    })
                    .unwrap_or_default(),
                None => connections
                    .iter()
                    .flat_map(|(k, list)| list.iter().map(move |c| (k.clone(), Arc::clone(c))))
                    .collect(),
            }
        };
        for (id, conn) in targets {
            let enabled = self.is_enabled(&id);
            let msg = json!({
                "type": "status",
                "agent_id": id,
                "enabled": enabled,
            });
            if let Ok(mut bytes) = serde_json::to_vec(&msg) {
                bytes.push(b'\n');
                let _ = (conn.write_line)(&bytes);
            }
        }
        self.emit_change();
    }

    pub fn quota_for(&self, agent_id: &str) -> Option<QuotaReport> {
        self.quotas
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(agent_id)
            .cloned()
    }

    pub fn quotas(&self) -> Vec<QuotaReport> {
        self.quotas
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }

    fn prepare_command(
        &self,
        agent_id: &str,
        command: &BridgeCommand,
    ) -> Result<(Arc<Connection>, String, Vec<u8>), String> {
        if !self.is_enabled(agent_id) {
            return Err(format!("Custom agent '{agent_id}' is not enabled"));
        }
        let owner_conn_id = command.session_id.as_deref().and_then(|sid| {
            self.session_owners
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&(agent_id.to_owned(), sid.to_owned()))
                .copied()
        });
        let conn = {
            let connections = self
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let list = connections
                .get(agent_id)
                .filter(|list| !list.is_empty())
                .ok_or_else(|| format!("Custom agent bridge '{agent_id}' is not connected"))?;
            owner_conn_id
                .and_then(|cid| list.iter().find(|c| c.conn_id == cid))
                .or_else(|| {
                    list.iter()
                        .rev()
                        .find(|c| c.info.capabilities.supports(&command.action))
                })
                .or_else(|| list.last())
                .cloned()
                .ok_or_else(|| format!("Custom agent bridge '{agent_id}' is not connected"))?
        };

        if !conn.info.capabilities.supports(&command.action) {
            return Err(format!(
                "Custom agent '{agent_id}' does not support '{}'",
                command.action
            ));
        }

        let id = format!("cmd_{}", uuid::Uuid::new_v4().simple());
        let mut envelope = json!({
            "type": "command",
            "id": id,
            "action": command.action,
        });
        if let Some(session_id) = command.session_id.as_deref().filter(|s| !s.is_empty()) {
            envelope["session_id"] = json!(session_id);
        }
        if let Some(text) = &command.text {
            envelope["text"] = json!(text);
        }
        if let Some(title) = command.title.as_deref().filter(|s| !s.is_empty()) {
            envelope["title"] = json!(title);
        }
        if command.require_reply {
            envelope["require_reply"] = json!(true);
        }
        if let Some(timeout_ms) = command.timeout_ms {
            envelope["timeout_ms"] = json!(timeout_ms);
        }
        if !command.attachments.is_empty() {
            envelope["attachments"] = json!(command.attachments);
        }

        let mut payload = serde_json::to_vec(&envelope).map_err(|e| e.to_string())?;
        payload.push(b'\n');
        if payload.len() > LINE_LIMIT {
            return Err("Custom bridge command exceeds maximum frame size".into());
        }
        Ok((conn, id, payload))
    }

    /// Starts an outbound command asynchronously, records it in the bounded
    /// in-memory command table (`state: "pending"`), and settles delivery in the
    /// background up to `total_timeout`. `on_reply` is invoked once when the
    /// command transitions to `"replied"` (either via an asynchronous upstream
    /// `session.turn.completed` event or directly via `command_result.reply`).
    pub fn start_command_async(
        self: &Arc<Self>,
        agent_id: &str,
        command: BridgeCommand,
        from: &str,
        want_reply: bool,
        total_timeout: Duration,
        on_reply: Option<Arc<dyn Fn(&CommandRecord) + Send + Sync>>,
    ) -> Result<CommandRecord, String> {
        let (conn, id, payload) = self.prepare_command(agent_id, &command)?;
        let now = now_ms();
        let record = CommandRecord {
            id: id.clone(),
            agent_id: agent_id.to_owned(),
            session_id: command.session_id.clone().filter(|s| !s.is_empty()),
            from: from.to_owned(),
            action: command.action.clone(),
            text: command.text.clone(),
            require_reply: want_reply || command.require_reply,
            created_at_ms: now,
            updated_at_ms: now,
            state: "pending".into(),
            reply: None,
            files: Vec::new(),
            error: None,
        };

        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                id.clone(),
                PendingCommand {
                    conn_id: conn.conn_id,
                    tx,
                },
            );
        if let Some(cb) = on_reply {
            self.reply_callbacks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id.clone(), cb);
        }

        {
            let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
            prune_records(&mut records, now);
            records.push_back(record.clone());
            while records.len() > MAX_COMMAND_RECORDS {
                if let Some(evicted) = records.pop_front() {
                    self.reply_callbacks
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&evicted.id);
                }
            }
        }

        if let Err(error) = (conn.write_line)(&payload) {
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            let err_msg = format!("Failed to send command to '{agent_id}': {error}");
            self.settle_record(&id, None, Some(err_msg.clone()));
            return Err(err_msg);
        }

        let hub = Arc::clone(self);
        let wait_id = id.clone();
        let wait_agent = agent_id.to_owned();
        let _ = std::thread::Builder::new()
            .name("agenthud-bridge-cmd-wait".into())
            .spawn(move || {
                match rx.recv_timeout(total_timeout) {
                    Ok(res) => {
                        hub.settle_record(&wait_id, Some(res), None);
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        hub.pending
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .remove(&wait_id);
                        hub.settle_record(
                            &wait_id,
                            None,
                            Some(format!(
                                "Custom agent '{wait_agent}' timed out waiting for command_result"
                            )),
                        );
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        hub.settle_record(
                            &wait_id,
                            None,
                            Some(format!(
                                "Custom agent '{wait_agent}' disconnected before replying"
                            )),
                        );
                    }
                }
            });

        Ok(record)
    }

    fn settle_record(
        &self,
        id: &str,
        result: Option<CommandResult>,
        transport_error: Option<String>,
    ) -> Option<CommandRecord> {
        let now = now_ms();
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        let rec = records.iter_mut().find(|r| r.id == id)?;
        // If an async `session.turn.completed` already marked this record
        // replied before `command_result` arrived, keep the reply intact.
        if rec.state == "replied" {
            return Some(rec.clone());
        }
        rec.updated_at_ms = now;
        match result {
            Some(res) if res.ok => {
                if let Some(sid) = res.session_id.filter(|s| !s.is_empty()) {
                    rec.session_id = Some(sid);
                }
                let reply = res.reply.filter(|s| !s.is_empty());
                if reply.is_some() {
                    rec.reply = reply;
                }
                if !res.files.is_empty() {
                    rec.files = res.files;
                }
                rec.error = None;
                rec.state = if rec.reply.is_some() || !rec.files.is_empty() {
                    "replied".into()
                } else if rec.action == "start_session" {
                    "started".into()
                } else {
                    "delivered".into()
                };
            }
            Some(res) => {
                rec.state = "failed".into();
                rec.error = Some(
                    res.error
                        .unwrap_or_else(|| format!("Custom agent rejected {}", rec.action)),
                );
            }
            None => {
                rec.state = "failed".into();
                rec.error = transport_error.or_else(|| Some("Custom agent command failed".into()));
            }
        }
        let cloned = rec.clone();
        drop(records);
        self.record_notify.notify_all();
        if cloned.state == "replied" {
            if let Some(cb) = self
                .reply_callbacks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(id)
            {
                cb(&cloned);
            }
        } else if cloned.state == "failed" {
            self.reply_callbacks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(id);
        }
        Some(cloned)
    }

    /// Correlates an asynchronous upstream `session.turn.completed` event
    /// (carrying `message` and optional downloaded `files`) to the newest
    /// awaiting `CommandRecord` for `agent_id` + `native_session_id`, waking
    /// `get_message(..., wait)` waiters and firing the return `hud:flight`.
    pub fn complete_turn_for_session(
        &self,
        agent_id: &str,
        native_session_id: &str,
        message: Option<String>,
        files: Vec<DownloadedFile>,
    ) {
        fn is_ephemeral_session(sid: Option<&str>) -> bool {
            match sid {
                None | Some("") | Some("default") | Some("new") => true,
                Some(s) => {
                    s.starts_with("tab-")
                        || s.starts_with("pending-")
                        || s.starts_with("muse-home")
                        || s.starts_with("chatgpt-home")
                }
            }
        }
        let now = now_ms();
        let matched = {
            let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
            prune_records(&mut records, now);
            let awaiting = |r: &CommandRecord| {
                r.agent_id == agent_id
                    && matches!(r.state.as_str(), "delivered" | "started" | "pending")
            };
            // Pass 1: exact native session_id match.
            let exact_idx = (!native_session_id.is_empty()).then(|| {
                records
                    .iter()
                    .rposition(|r| awaiting(r) && r.session_id.as_deref() == Some(native_session_id))
            }).flatten();
            // Pass 2: fallback for start_session or ephemeral session IDs (e.g. "tab-123" -> real conv ID).
            let target_idx = exact_idx.or_else(|| {
                records.iter().rposition(|r| {
                    awaiting(r)
                        && (r.action == "start_session"
                            || is_ephemeral_session(r.session_id.as_deref()))
                })
            });
            target_idx.map(|idx| {
                let r = &mut records[idx];
                if !native_session_id.is_empty() {
                    r.session_id = Some(native_session_id.to_owned());
                }
                if let Some(text) = message.filter(|s| !s.is_empty()) {
                    r.reply = Some(text);
                }
                if !files.is_empty() {
                    r.files = files;
                }
                r.state = "replied".into();
                r.updated_at_ms = now;
                r.clone()
            })
        };
        let Some(rec) = matched else {
            return;
        };
        self.record_notify.notify_all();
        if let Some(cb) = self
            .reply_callbacks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&rec.id)
        {
            cb(&rec);
        }
    }

    /// Waits up to `max_wait` for command `id` to leave `"pending"` (fast
    /// delivery ack). Returns `None` if `id` is not a known custom-bridge record.
    pub fn wait_command(&self, id: &str, max_wait: Duration) -> Option<CommandRecord> {
        let deadline = Instant::now() + max_wait;
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        prune_records(&mut records, now_ms());
        loop {
            let current = records.iter().find(|r| r.id == id)?.clone();
            if current.state != "pending" {
                return Some(current);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Some(current);
            }
            let (guard, _) = self
                .record_notify
                .wait_timeout(records, left)
                .unwrap_or_else(PoisonError::into_inner);
            records = guard;
        }
    }

    /// Waits up to `max_wait` for command `id` to reach `"replied"` or `"failed"`
    /// (used by `get_message(id, wait)`). Wakes immediately on `Condvar` when
    /// `session.turn.completed` arrives.
    pub fn wait_for_reply(&self, id: &str, max_wait: Duration) -> Option<CommandRecord> {
        let deadline = Instant::now() + max_wait;
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        prune_records(&mut records, now_ms());
        loop {
            let current = records.iter().find(|r| r.id == id)?.clone();
            if matches!(current.state.as_str(), "replied" | "failed") {
                return Some(current);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Some(current);
            }
            let (guard, _) = self
                .record_notify
                .wait_timeout(records, left)
                .unwrap_or_else(PoisonError::into_inner);
            records = guard;
        }
    }

    /// Returns recent custom-bridge command records, newest first.
    pub fn recent_commands(&self, limit: usize) -> Vec<CommandRecord> {
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        prune_records(&mut records, now_ms());
        records.iter().rev().take(limit).cloned().collect()
    }

    /// Dispatch a downstream command to a connected, enabled custom agent
    /// bridge and wait up to `timeout` for its `command_result`.
    /// When `command.session_id` matches a live connection in `session_owners`,
    /// routes strictly to that connection; otherwise routes to the most recently
    /// registered live connection for `agent_id`.
    pub fn send_command(
        &self,
        agent_id: &str,
        command: BridgeCommand,
        timeout: Duration,
    ) -> Result<CommandResult, String> {
        let (conn, id, payload) = self.prepare_command(agent_id, &command)?;

        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                id.clone(),
                PendingCommand {
                    conn_id: conn.conn_id,
                    tx,
                },
            );

        if let Err(error) = (conn.write_line)(&payload) {
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            return Err(format!("Failed to send command to '{agent_id}': {error}"));
        }

        match rx.recv_timeout(timeout) {
            Ok(result) => Ok(result),
            Err(RecvTimeoutError::Timeout) => {
                self.pending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id);
                Err(format!(
                    "Custom agent '{agent_id}' timed out waiting for command_result"
                ))
            }
            Err(RecvTimeoutError::Disconnected) => Err(format!(
                "Custom agent '{agent_id}' disconnected before replying"
            )),
        }
    }

    pub(crate) fn ensure_data_dir(&self, data: &Path) {
        let mut slot = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(data.to_path_buf());
        }
    }

    pub(crate) fn register_connection(
        &self,
        info: AgentInfo,
        write_line: LineWriter,
        close: Closer,
    ) -> u64 {
        let conn_id = self.next_conn_id.fetch_add(1, Ordering::AcqRel) + 1;
        let agent_id = info.agent_id.clone();
        let ext_id = info.extension_id.clone();
        let connection = Arc::new(Connection {
            conn_id,
            info: info.clone(),
            write_line,
            close,
        });
        {
            let mut connections = self
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let mut discovered = self
                .discovered
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            // If an extension was renamed under the same extension_id (e.g.
            // custom-dots -> custom-chatgpt), prune stale disconnected,
            // disabled entries sharing that extension_id.
            if let Some(ext) = ext_id.as_deref() {
                discovered.retain(|other_id, other_info| {
                    other_id == &agent_id
                        || other_info.extension_id.as_deref() != Some(ext)
                        || connections.get(other_id).is_some_and(|list| !list.is_empty())
                        || self.is_enabled(other_id)
                });
            }
            discovered.insert(agent_id.clone(), info);
            // Allow multiple concurrent live connections sharing the same agent_id
            // (never kick/close existing live connections).
            connections.entry(agent_id).or_default().push(connection);
        }
        self.emit_change();
        conn_id
    }

    pub(crate) fn record_session_owner(&self, agent_id: &str, session_id: &str, conn_id: u64) {
        if session_id.is_empty() {
            return;
        }
        self.session_owners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((agent_id.to_owned(), session_id.to_owned()), conn_id);
    }

    pub(crate) fn touch_seen(&self, agent_id: &str) {
        let now = now_ms();
        if let Some(info) = self
            .discovered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_mut(agent_id)
        {
            info.last_seen_at_ms = now;
        }
    }

    pub(crate) fn unregister_connection(&self, agent_id: &str, conn_id: u64) {
        let mut removed = false;
        {
            let mut connections = self
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(list) = connections.get_mut(agent_id) {
                let before = list.len();
                list.retain(|conn| conn.conn_id != conn_id);
                removed = list.len() != before;
                if list.is_empty() {
                    connections.remove(agent_id);
                }
            }
        }
        self.session_owners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|_, owner| *owner != conn_id);
        self.touch_seen(agent_id);
        self.fail_pending_for(conn_id);
        if removed {
            self.emit_change();
        }
    }

    pub(crate) fn resolve_command(&self, conn_id: u64, result: CommandResult) {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        if pending
            .get(&result.id)
            .is_some_and(|entry| entry.conn_id == conn_id)
        {
            if let Some(entry) = pending.remove(&result.id) {
                let _ = entry.tx.send(result);
            }
        }
    }

    pub(crate) fn record_quota(&self, report: QuotaReport) {
        self.quotas
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(report.agent_id.clone(), report);
    }

    pub(crate) fn disconnect_all(&self) {
        let active: Vec<Arc<Connection>> = self
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .flat_map(|list| list.iter().cloned())
            .collect();
        self.connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.session_owners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        for conn in active {
            (conn.close)();
        }
    }

    fn fail_pending_for(&self, conn_id: u64) {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|_, entry| entry.conn_id != conn_id);
    }
}

fn prune_records(records: &mut VecDeque<CommandRecord>, now: i64) {
    while let Some(front) = records.front() {
        if now.saturating_sub(front.updated_at_ms) > RECORD_RETENTION_MS {
            records.pop_front();
        } else {
            break;
        }
    }
}

pub(super) enum HelloOutcome {
    Accepted { info: AgentInfo, ack: Value },
    Rejected { ack: Value },
}

/// Shared v1 handshake parser used by both Unix domain socket and Windows
/// Named Pipe transports.
pub(super) fn parse_hello(data: &Path, line: &[u8]) -> HelloOutcome {
    let Ok(hello) = serde_json::from_slice::<Value>(line) else {
        return HelloOutcome::Rejected {
            ack: json!({"type":"hello_ack","ok":false,"error":"Invalid JSON in hello"}),
        };
    };
    if hello["type"] != "hello" {
        return HelloOutcome::Rejected {
            ack: json!({"type":"hello_ack","ok":false,"error":"First message must be hello"}),
        };
    }
    let version = hello["version"].as_u64().unwrap_or(0) as u32;
    if version != PROTOCOL_VERSION {
        return HelloOutcome::Rejected {
            ack: json!({
                "type": "hello_ack",
                "ok": false,
                "error": format!("Unsupported bridge protocol version {version}"),
            }),
        };
    }
    let Some(agent_id) = hello["agent_id"].as_str().filter(|s| custom::valid_id(s)) else {
        return HelloOutcome::Rejected {
            ack: json!({
                "type": "hello_ack",
                "ok": false,
                "error": "Invalid custom agent_id (expected custom-<slug>)",
            }),
        };
    };
    let registered_name = custom::registered(data, agent_id);
    let enabled = registered_name.is_some();
    let capabilities: Capabilities = hello
        .get("capabilities")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let display_name = registered_name
        .or_else(|| {
            hello["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| custom::valid_name(s))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| agent_id.to_owned());
    let icon = hello["icon"]
        .as_str()
        .map(str::trim)
        .filter(|s| custom::valid_icon(s))
        .map(str::to_owned);
    let browser = hello["browser"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= 80 && !s.chars().any(char::is_control))
        .map(str::to_owned);
    let extension_id = hello["extension_id"]
        .as_str()
        .or_else(|| hello["extensionId"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(char::is_control))
        .map(str::to_owned);

    let now = now_ms();
    let info = AgentInfo {
        agent_id: agent_id.to_owned(),
        name: display_name.clone(),
        icon,
        browser,
        extension_id,
        version,
        capabilities,
        connected_at_ms: now,
        last_seen_at_ms: now,
    };
    let ack = json!({
        "type": "hello_ack",
        "ok": true,
        "agent_id": info.agent_id,
        "name": display_name,
        "version": PROTOCOL_VERSION,
        "enabled": enabled,
    });
    HelloOutcome::Accepted { info, ack }
}

/// Shared upstream NDJSON line handler used by both Unix and Windows transports.
pub(super) fn handle_upstream_message(
    data: &Path,
    hub: &Arc<BridgeHub>,
    conn_id: u64,
    agent_id: &str,
    line: &[u8],
    reminders: &crate::hooks::reminders::Reminders,
    wake: &crate::hooks::Wake,
) {
    if line.iter().all(|b| b.is_ascii_whitespace()) {
        return;
    }
    let Ok(msg) = serde_json::from_slice::<Value>(line) else {
        return;
    };
    hub.touch_seen(agent_id);
    match msg["type"].as_str() {
        Some("event") => {
            if let Some(event) = msg.get("event") {
                let sid = event["session_id"].as_str().unwrap_or_default();
                if !sid.is_empty() {
                    hub.record_session_owner(agent_id, sid, conn_id);
                }
                if custom::receive(data, agent_id, event, reminders) {
                    wake();
                }
                if custom::registered(data, agent_id).is_some()
                    && event["type"] == "session.turn.completed"
                {
                    let message = event["message"].as_str().map(str::to_owned);
                    let files: Vec<DownloadedFile> = event
                        .get("files")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default();
                    hub.complete_turn_for_session(agent_id, sid, message, files);
                }
            }
        }
        Some("command_result") => {
            if let Some(id) = msg["id"].as_str().filter(|s| !s.is_empty()) {
                let files: Vec<DownloadedFile> = msg
                    .get("files")
                    .cloned()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or_default();
                let session_id = msg["session_id"].as_str().map(str::to_owned);
                if let Some(sid) = session_id.as_deref().filter(|s| !s.is_empty()) {
                    hub.record_session_owner(agent_id, sid, conn_id);
                }
                let result = CommandResult {
                    id: id.to_owned(),
                    ok: msg["ok"].as_bool().unwrap_or(false),
                    session_id,
                    reply: msg["reply"].as_str().map(str::to_owned),
                    files,
                    error: msg["error"].as_str().map(str::to_owned),
                };
                hub.resolve_command(conn_id, result);
            }
        }
        Some("quota") => {
            if custom::registered(data, agent_id).is_some() {
                if let Some(quota) = msg.get("quota").filter(|v| !v.is_null()) {
                    let provider = msg["provider"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(agent_id)
                        .to_owned();
                    hub.record_quota(QuotaReport {
                        agent_id: agent_id.to_owned(),
                        provider,
                        quota: quota.clone(),
                        received_at: now_ms(),
                    });
                }
            }
        }
        Some("hud_call") => {
            let Some(id) = msg["id"].as_str().filter(|s| !s.is_empty()) else {
                return;
            };
            if custom::registered(data, agent_id).is_none() {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": "Agent bridge is not enabled",
                    }),
                );
                return;
            }
            let Some(method) = msg["method"].as_str().filter(|s| !s.is_empty()) else {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": "hud_call method is required",
                    }),
                );
                return;
            };
            if !HUD_CALL_METHODS.contains(&method) {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": format!("Unsupported hud_call method '{method}'"),
                    }),
                );
                return;
            }
            let Some(handler) = hub.hud_call_handler() else {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": "Agent HUD messaging is not ready",
                    }),
                );
                return;
            };
            let arguments = msg.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let hub = Arc::clone(hub);
            let agent_id = agent_id.to_owned();
            let id = id.to_owned();
            let method = method.to_owned();
            let _ = std::thread::Builder::new()
                .name("agenthud-bridge-hud-call".into())
                .spawn(move || {
                    let reply = match handler(&agent_id, &method, arguments) {
                        Ok(result) => json!({
                            "type": "hud_result",
                            "id": id,
                            "ok": true,
                            "result": result,
                        }),
                        Err(error) => json!({
                            "type": "hud_result",
                            "id": id,
                            "ok": false,
                            "error": error,
                        }),
                    };
                    hub.write_to_connection(&agent_id, conn_id, &reply);
                });
        }
        _ => {}
    }
}

#[cfg(test)]
mod attachment_tests {
    use super::*;

    #[test]
    fn load_attachments_validates_mime_size_count_and_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let png_path = dir.path().join("shot.png");
        let md_path = dir.path().join("notes.MD");
        let bin_path = dir.path().join("blob.unknownext");
        std::fs::write(&png_path, b"\x89PNG\r\n\x1a\nhello").unwrap();
        std::fs::write(&md_path, b"# Title").unwrap();
        std::fs::write(&bin_path, b"raw").unwrap();

        let loaded = load_attachments(&[
            png_path.to_string_lossy().into_owned(),
            md_path.to_string_lossy().into_owned(),
            bin_path.to_string_lossy().into_owned(),
        ])
        .unwrap();
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded[0].name, "shot.png");
        assert_eq!(loaded[0].mime, "image/png");
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(&loaded[0].base64)
                .unwrap(),
            b"\x89PNG\r\n\x1a\nhello"
        );
        assert_eq!(loaded[1].mime, "text/markdown");
        assert_eq!(loaded[2].mime, "application/octet-stream");

        // Reject missing file & directory
        assert!(load_attachments(&[dir.path().join("missing.png").to_string_lossy().into_owned()]).is_err());
        assert!(load_attachments(&[dir.path().to_string_lossy().into_owned()]).is_err());

        // Reject >4 files
        let p = png_path.to_string_lossy().into_owned();
        assert!(load_attachments(&[p.clone(), p.clone(), p.clone(), p.clone(), p]).is_err());

        // Reject oversized file (>600 KiB)
        let big = dir.path().join("big.bin");
        std::fs::write(&big, vec![0u8; MAX_ATTACHMENT_BYTES + 1]).unwrap();
        assert!(load_attachments(&[big.to_string_lossy().into_owned()]).is_err());
    }
}
