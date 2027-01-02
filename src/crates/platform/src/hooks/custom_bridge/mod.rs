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

mod commands;
mod protocol;
pub use protocol::*;
type LineWriter = Arc<dyn Fn(&[u8]) -> Result<(), String> + Send + Sync>;
type Closer = Arc<dyn Fn() + Send + Sync>;
type ChangeCallback = Arc<dyn Fn() + Send + Sync>;
pub type HudCallHandler = Arc<dyn Fn(&str, &str, Value) -> Result<Value, String> + Send + Sync>;

/// Reverse calls share a journal identity per plugin. It has no conversation
/// to receive a new turn, so replies are collected by receipt instead.
pub fn caller_session_id(agent_id: &str) -> String {
    format!("{agent_id}:bridge")
}

pub(crate) fn is_bridge_caller(client: &str, session: &str) -> bool {
    custom::valid_id(client) && session == caller_session_id(client)
}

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
        *self
            .on_change
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(cb);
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
        let data = self
            .data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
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
        let data = self
            .data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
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
                        || connections
                            .get(other_id)
                            .is_some_and(|list| !list.is_empty())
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
