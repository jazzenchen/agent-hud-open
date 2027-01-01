//! Sends words into running agent sessions (Claude Code, Codex, Antigravity,
//! DeepSeek Harness) and starts new ones. The host supplies the sessions it
//! knows; nothing here discovers transcripts, starts a collector, resumes a
//! second engine or installs clients.

/// Time for an agent to acknowledge a start or a message, independent of turn duration.
pub(crate) const DELIVERY_TIMEOUT: Duration = Duration::from_secs(60);

pub mod acp;
mod antigravity;
mod asked;
mod channels;
pub use channels::{session_channel, SessionHosts};
mod choices;
mod claude;
mod codex;
pub use agent_hud_agents::codex::brand::SHARING as CODEX_SHARING;
pub use codex::shared::{
    bind_codex_requests, configure_codex_sharing, restore_codex_sharing, stop_codex_sharing,
};
#[cfg(windows)]
pub use codex::shared::{desktop_bridge, launch_shared_desktop};
mod controls;
pub use controls::{Holding, TurnControls};
/// The kind of engine the person chose alone for Codex, where one is (agents
/// `brand::Choice`). With the command line alone, the desktop app is not asked
/// to run a message: a thread nothing holds runs it in `codex exec`.
pub fn codex_pinned() -> Option<agent_hud_agents::brand::Kind> {
    crate::brand::chosen(&agent_hud_agents::codex::brand::BRAND).kind()
}
mod deepseek;
mod driver;
pub(crate) mod events;
mod files;
#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
mod gemini;
mod grok;
mod handoffs;
mod journal;
mod lifecycle;
mod manager_folders;
pub use lifecycle::Lifecycle;
pub mod kap;
pub mod models;
pub mod process;
mod provider;
mod qwen;
mod reach;
mod seize;
mod sending;
pub mod slash;
mod way;
/// Whether a phone may continue an agent's sessions, by its brand.
pub use crate::brand::phone_continues as brand_phone_continues;
mod service;
mod setup;
mod starts;
mod steer;
mod take_back;
mod targets;
pub mod undelivered;
pub mod uploads;
// What sending and starting need from the operating system: private files
// and folders, where apps and command lines are installed, and how a client
// link opens. macOS and Linux share `unix.rs`.
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod host;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod host;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod host;
#[cfg(unix)]
mod unix;

pub use antigravity::{
    desktop_installed as antigravity_desktop_installed, AntigravityTransport,
    NativeAntigravityTransport,
};
pub use choices::MessageChoices;
pub use claude::ClaudeChannel;
pub use codex::{
    desktop_installed as codex_desktop_installed,
    open_threads_excluding as codex_open_threads_excluding, thread_active as codex_thread_active,
    thread_archived as codex_thread_archived, thread_open as codex_thread_open, CodexTransport,
    NativeCodexTransport, QueueRoute,
};
pub use deepseek::DeepSeekChannel;
pub use driver::{
    Along, Came, Cannot, Hold, Holder, SessionDrivers, SessionRef, Takeover, WayIn, Why as NotNow,
};
pub use files::atomic_json;
pub use handoffs::Handoffs;
pub use host::private_dir;
pub use seize::WAITS as TAKES_OVER_AFTER_TURN;
use serde::{Deserialize, Serialize};
pub use service::hook_session_key;
use service::valid_session_id;
pub use slash::SlashCommand;
pub use starts::{failure_words, refusal_code as start_refusal_code};
pub use starts::{
    installed_agy, AppChoices, ClaudeMove, ClientChoices, HandoffCheck, KeptRefusal,
    PermissionLevel, SessionStarts, StartApp, StartConfig, StartOffer, StartReceipt, StartRequest,
    Unstarted, BYPASS_UNCONSENTED,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
pub use take_back::TakenBack;
pub use targets::{takes_messages_on, Capability, ReachableTarget};

pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "reason", rename_all = "camelCase")]
pub enum Failure {
    InvalidInput(String),
    Unavailable(String),
    Unsupported(String),
    Rejected(String),
    TimedOut,
    Protocol(String),
    AcceptanceUncertain,
    IdentityConflict,
    Io(String),
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Failure {}
impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        if matches!(
            e.kind(),
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
        ) {
            Self::TimedOut
        } else {
            Self::Io(e.to_string())
        }
    }
}

/// Why a message does not go into a Claude Code session: the agent's
/// incoming message switch is off.
pub const CLAUDE_MESSAGES_OFF: &str = "Sending messages to Claude Code is off (Settings → Agents)";
/// The same, for a DeepSeek Harness session.
pub const DEEPSEEK_MESSAGES_OFF: &str =
    "Sending messages to DeepSeek Harness is off (Settings → Agents)";

/// Why a steer that names no turn was refused: the session has no turn in
/// progress, so nothing was sent.
pub const NO_TURN_TO_STEER: &str = "No turn is in progress to steer";

pub use agent_hud_agents::access::{route, Access, Basis, By, Closed, Route, Use, Why};
use asked::{check_open, closed_entirely, closed_for_all, closed_notice};
pub use asked::{closed, Asked};
pub use provider::{wakes_idle, Abilities, Client, Idle, Provider, Starts, Takes};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PromptForm {
    #[default]
    Labelled,
    Own,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    #[default]
    Automatic,
    Start,
    Steer,
    Enqueue,
    Interrupt,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeliveryState {
    Waiting,
    Taken,
    Started,
    Steered,
    Queued,
    Refused,
    CancelRequested,
    Cancelled,
    Expired,
    Uncertain,
    Failed,
    Interrupted,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionTarget {
    pub provider: Provider,
    pub session_id: String,
    /// Codex thread identity can differ from the transcript/session identity.
    pub thread_id: Option<String>,
    pub parent_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendRequest {
    pub provider: Provider,
    pub session_id: String,
    /// Caller-owned identity, stable across reconnects/retries.
    pub request_id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub form: PromptForm,
    #[serde(default)]
    pub operation: Operation,
    pub expected_turn_id: Option<String>,
    /// The model the session runs from these words on, as `list_models`
    /// names it; none keeps the client's own choice. Only clients that take
    /// one with a message do (`models::per_message`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<crate::delivery::models::RequestedModel>,
    /// The thinking level the session runs at from these words on, where
    /// the route this message takes applies one (`LocalClients::message_choices`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    /// A permission level the client offers (`SessionStarts::permission_levels`),
    /// from these words on, where the route applies one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<String>,
    /// Pictures that go with the words, as files on this computer, where the
    /// route takes them as pictures; their paths are in `text` too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<PathBuf>,
}
impl SendRequest {
    /// Whether it names a thinking level or permission level, which only some
    /// routes apply (`LocalClients::message_choices`).
    pub fn sets_session(&self) -> bool {
        self.reasoning_effort.is_some() || self.permission.is_some()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    /// The transport used for this request. A shared mailbox can be claimed
    /// by several transports, so it has no channel until one takes the words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<agent_hud_agents::brand::Means>,
    pub provider: Provider,
    pub session_id: String,
    pub thread_id: Option<String>,
    pub request_id: String,
    pub client_request_id: String,
    pub turn_id: Option<String>,
    pub owner_client_id: Option<String>,
    pub state: DeliveryState,
    pub at_ms: u64,
    pub reason: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalClientPaths {
    pub claude_channel: PathBuf,
    pub codex_data: PathBuf,
    pub receipts: PathBuf,
}

/// One host owns this service. Clone the Arc, not a second service instance: the
/// per-session gate preserves send order without serializing unrelated clients.
pub struct LocalClients {
    paths: LocalClientPaths,
    manager_folders: Arc<manager_folders::ManagerFolders>,
    hosts: channels::HostCache,
    targets: Mutex<Vec<SessionTarget>>,
    gates: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    codex: Arc<dyn CodexTransport>,
    antigravity: Arc<dyn AntigravityTransport>,
    /// The folder Agent HUD's DeepSeek Harness plugin shares with the app;
    /// none, and no Harness session takes a message.
    deepseek: Option<DeepSeekChannel>,
    timeout: Duration,
    /// The folder whose hook inbox records which of Agent HUD's surfaces
    /// sent each prompt (`delivered`); none records nothing.
    deliveries: Option<PathBuf>,
    /// The clients driven through their ACP servers; none, and an idle
    /// session of theirs waits for its next turn's end (`acp::AcpDriver`).
    acp: Option<acp::AcpDriver>,
    /// Kimi Code's KAP server; where it is set, Kimi's idle sessions are
    /// opened through it and never over ACP (`kap::KapDriver`).
    kap: Option<kap::KapDriver>,
    /// What Agent HUD has closed; tests of closed code open it.
    access: Access,
    /// Each session's permission level as Agent HUD set it, by client and
    /// session: at its start, or with a message since (`permission_mode`).
    modes: Mutex<HashMap<(Provider, String), String>>,
    /// The receipt files read so far, as they stood when read: each is read
    /// again only once it changed (`journal::Known`).
    known: Mutex<journal::Known>,
    /// Taking sessions over for the person's messages (`seize`).
    claude_sessions: Arc<claude::managed::Pool>,
    seizing: seize::Seizing,
}

pub(crate) fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
pub(crate) fn valid_uuid(value: &str) -> bool {
    uuid::Uuid::parse_str(value).is_ok()
}
pub(crate) fn antigravity_cascade_id(value: &str) -> &str {
    value.strip_prefix("antigravity:").unwrap_or(value)
}
pub(crate) fn millis(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

#[cfg(test)]
mod tests;
