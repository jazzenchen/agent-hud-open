//! Starting new sessions from the phone, the HUD or an MCP caller: the
//! folders each client offers, one start per request identity, and moving a
//! Claude Code background job into the desktop app once its turn stopped.
//! DeepSeek Harness has no command that starts a session: Agent HUD's plugin
//! in a running Harness host makes it (`delivery::deepseek`). Pi and OpenCode
//! start one as a run of their command line (`runs`).
use super::process::{NativeProcessRunner, ProcessRunner};
use super::*;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
};

mod acp;
mod antigravity_cli;
mod choices;
mod clients;
// Windows refreshes the Desktop catalog in the background.
#[cfg(windows)]
#[path = "codex_projects_windows.rs"]
mod codex_host;
#[cfg(unix)]
#[path = "codex_projects_unix.rs"]
mod codex_host;
mod commands;
mod consent;
mod handoff;
mod kap;
mod offers;
mod remote;
mod request;
mod runs;
pub(super) mod start;
mod trae;
mod trust;
#[cfg(any(test, feature = "fixtures"))]
pub(in crate::delivery) use trust::claude_key;
mod workspaces;
pub use antigravity_cli::installed_agy;
pub(crate) use antigravity_cli::read_head;
pub use choices::{AppChoices, ClientChoices, PermissionLevel};
pub(super) use clients::CLAUDE_CLI_NEEDED;
use commands::client_environment;
#[cfg(test)]
use commands::own_program;
pub(super) use commands::{environment, plan};
pub use consent::{failure_words, refusal_code, BYPASS_UNCONSENTED};
pub(super) use handoff::started_jobs;
pub use handoff::ClaudeMove;
#[cfg(test)]
pub(super) use offers::started;
pub use offers::KeptRefusal;
pub use request::{OfferedLevel, StartApp, StartOffer, StartReceipt, StartRequest, Unstarted};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartConfig {
    pub home: PathBuf,
    pub claude_config: PathBuf,
    pub codex_data: PathBuf,
    /// Claude Code's and Codex's command lines when they are fixed, as in
    /// tests; None, as [`StartConfig::find`] leaves them, has each looked
    /// for at each use ([`StartConfig::claude`], [`StartConfig::codex`]).
    pub claude_executable: Option<PathBuf>,
    pub codex_executable: Option<PathBuf>,
    /// Antigravity's command line when it is fixed, as in tests; None, as
    /// [`StartConfig::find`] leaves it, has it looked for at each use, so one
    /// installed after launch is found.
    #[serde(default)]
    pub antigravity_executable: Option<PathBuf>,
    /// Not read by starts, which look for the desktop apps on disk at every
    /// start; kept so a saved configuration keeps its shape.
    #[serde(default)]
    pub claude_desktop: bool,
    #[serde(default)]
    pub codex_desktop: bool,
    pub task_root: PathBuf,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
}
impl StartConfig {
    /// The Codex a message goes through (`codex::hand`): a Codex looked for
    /// at each use, the apps' own copies first
    /// (`QueueRoute::programs`), in the environment it starts sessions in.
    /// None when no Codex is here now.
    pub fn codex_queue(&self) -> Option<QueueRoute> {
        self.codex()?;
        Some(QueueRoute {
            executable: self.codex_executable.clone(),
            environment: environment(self),
            applications: self.codex_applications(),
        })
    }
    /// Codex's command line now, looked for at this use, so the path set in
    /// Settings, one an update moved (a Windows Store package's folder names
    /// its version) or one installed later is found without a restart
    /// (agent-hud-open#231). A fixed one is taken while it is still there.
    /// Use the same priority as queued messages so both app-servers see
    /// the same model catalog (agent-hud-open#366).
    pub fn codex(&self) -> Option<PathBuf> {
        crate::os::follow_engine(self.codex_executable.as_deref(), || {
            codex_program(crate::installs::programs(
                &self.home,
                &client_environment(self),
                "codex",
            ))
        })
    }
    /// Where the Codex desktop app is: its app folders on macOS, its own
    /// programs on Windows, none on Linux.
    pub fn codex_applications(&self) -> Vec<PathBuf> {
        host::codex_applications(&self.home)
    }
}

fn codex_program(programs: crate::installs::Programs) -> Option<PathBuf> {
    codex::queue_order(programs).into_iter().next()
}

/// Whether a started Claude job can move into the desktop app now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandoffCheck {
    /// Its turn still runs, or nothing says it stopped yet; look again later.
    Wait,
    /// Its turn stopped and nothing else holds the session.
    Ready,
    /// It will never move: the reason is kept on its receipt.
    Drop(String),
}

/// How long live desktop-app probes are cached per provider so refreshing
/// `startFolders` does not repeatedly enumerate processes, shortcuts and
/// Windows Store packages.
const DESKTOP_CACHE_TTL: Duration = Duration::from_secs(60);

/// Looks for a client's command line by the name its descriptor gives.
pub(super) type Finds = fn(&StartConfig, &str) -> Option<PathBuf>;

pub struct SessionStarts {
    pub(super) claude_sessions: std::sync::OnceLock<Arc<claude::managed::Pool>>,
    config: StartConfig,
    pub(super) receipts: PathBuf,
    offers: Vec<StartOffer>,
    pub(super) runner: Arc<dyn ProcessRunner>,
    /// Test override for desktop app entries (`set_application_folders`); none
    /// asks the host adapter (`host::desktop_installed`) with a 60s TTL cache.
    applications: Option<Vec<PathBuf>>,
    antigravity_running: fn() -> bool,
    desktop_cache: Mutex<HashMap<Provider, (std::time::Instant, bool)>>,
    codex_projects: codex_host::ProjectCatalog,
    /// The folder Agent HUD's DeepSeek Harness plugin shares with the app;
    /// none, and no Harness session is offered or started.
    deepseek: Option<DeepSeekChannel>,
    /// Pi's and OpenCode's command lines as a test names them; none, and
    /// they are looked up on disk at every offer and start (`command`).
    commands: Option<HashMap<Provider, PathBuf>>,
    /// The clients' ACP servers, shared with sends (`LocalClients::acp`);
    /// none, and no session is offered or started over ACP.
    acp: Option<super::acp::AcpDriver>,
    codex_requests: Option<agent_hud_core::requests::Requests>,
    /// Kimi Code's KAP server, shared with sends (`LocalClients::kap`);
    /// where it is set, Kimi starts through it and never over ACP.
    kap: Option<super::kap::KapDriver>,
    /// Agent HUD's shared hook channel; none, and TRAE CN is never offered or
    /// started. A fresh explicit receiver capability is checked on each use.
    trae_channel: Option<PathBuf>,
    /// What Agent HUD has closed; tests of closed code open it.
    access: Access,
}
impl SessionStarts {
    pub fn with_codex_requests(mut self, requests: agent_hud_core::requests::Requests) -> Self {
        self.codex_requests = Some(requests);
        self
    }

    pub fn new(config: StartConfig, receipts: PathBuf) -> Result<Self> {
        Self::with_runner(config, receipts, Arc::new(NativeProcessRunner))
    }
    pub fn with_runner(
        config: StartConfig,
        receipts: PathBuf,
        runner: Arc<dyn ProcessRunner>,
    ) -> Result<Self> {
        if !config.home.is_absolute()
            || !config.claude_config.is_absolute()
            || !config.codex_data.is_absolute()
            || !config.task_root.is_absolute()
            || !receipts.is_absolute()
        {
            return Err(Failure::InvalidInput(
                "Explicit start paths must be absolute".into(),
            ));
        }
        private_dir(&receipts)?;
        Ok(Self {
            config,
            receipts,
            claude_sessions: Default::default(),
            offers: Vec::new(),
            runner,
            applications: None,
            antigravity_running: crate::clients::antigravity::service::Conversations::app_runs,
            desktop_cache: Mutex::new(HashMap::new()),
            codex_projects: Default::default(),
            deepseek: None,
            commands: None,
            acp: None,
            codex_requests: None,
            kap: None,
            trae_channel: None,
            access: Access::BUILT_IN,
        })
    }
    /// Harness sessions start through Agent HUD's plugin and the folder it
    /// shares with the app (`LocalClients::deepseek_channel`).
    pub fn with_deepseek_channel(mut self, channel: Option<DeepSeekChannel>) -> Self {
        self.deepseek = channel;
        self
    }
    /// The hook channel the local TRAE CN receiver watches. Its explicit
    /// capability, scoped to one bound project, gates offers and starts.
    pub fn with_trae_channel(mut self, channel: Option<PathBuf>) -> Self {
        self.trae_channel = channel;
        self
    }
    /// What the session drivers share with the starts: the clients' places,
    /// the folder of receipts and notes, and how a command line is run.
    pub(super) fn parts(&self) -> (&StartConfig, &Path, &Arc<dyn ProcessRunner>) {
        (&self.config, &self.receipts, &self.runner)
    }
    /// Where the session drivers look for a client's command line: tests
    /// that name the commands (`set_commands`) find none of this computer's.
    pub(super) fn finds(&self) -> Finds {
        match &self.commands {
            None => |config, name| config.program(name),
            Some(_) => |_, _| None,
        }
    }
    /// Tests run the code behind a closed use; the app never does.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn with_access(mut self, access: Access) -> Self {
        self.access = access;
        self
    }
    /// Tests look for desktop apps in fixture folders instead of this computer's.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn set_application_folders(&mut self, folders: Vec<PathBuf>) {
        self.applications = Some(folders);
        self.antigravity_running = || false;
    }
    /// Tests name Pi's and OpenCode's command lines instead of this
    /// computer's: those not named are not installed.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn set_commands(&mut self, commands: HashMap<Provider, PathBuf>) {
        self.commands = Some(commands);
    }
    /// The command line of a client started as a run (Pi, OpenCode), looked
    /// up on disk each time, so one installed or removed while the app runs
    /// is offered or dropped at once. The desktop app of OpenCode carries one.
    fn command(&self, provider: Provider) -> Option<PathBuf> {
        if let Some(commands) = &self.commands {
            return commands.get(&provider).cloned();
        }
        let name = match provider {
            Provider::Pi => "pi",
            Provider::OpenCode => "opencode",
            _ => return None,
        };
        crate::os::find_engine(&self.config.home, &self.client_environment(), name)
    }
    /// The environment a started client sees: this app's own, with the
    /// configured variables and the command folders on its `PATH`.
    fn client_environment(&self) -> HashMap<String, String> {
        client_environment(&self.config)
    }
    fn executable(&self, provider: Provider) -> Option<PathBuf> {
        match provider {
            Provider::Claude => self.config.claude(),
            Provider::Codex => self.config.codex(),
            Provider::Antigravity => self.config.antigravity_executable.clone(),
            Provider::Gemini
            | Provider::DeepSeek
            | Provider::Cursor
            | Provider::Trae
            | Provider::WorkBuddy
            | Provider::ZCode
            | Provider::Qoder
            | Provider::Kimi
            | Provider::Pi
            | Provider::OpenCode => None,
        }
    }
    /// Whether the client's desktop app is installed (cached for 60s when
    /// probing the host live): Claude (macOS), Codex/ChatGPT,
    /// Antigravity/Antigravity IDE, DeepSeek Harness.
    pub(super) fn desktop(&self, provider: Provider) -> bool {
        if let Some(entries) = &self.applications {
            return desktop_in(entries, provider);
        }
        self.desktop_cached(provider, std::time::Instant::now(), |provider| {
            host::desktop_installed(&self.config.home, provider)
        })
    }
    fn desktop_cached(
        &self,
        provider: Provider,
        now: std::time::Instant,
        probe: impl FnOnce(Provider) -> bool,
    ) -> bool {
        if let Ok(cache) = self.desktop_cache.lock() {
            if let Some(&(at, installed)) = cache.get(&provider) {
                if now.saturating_duration_since(at) < DESKTOP_CACHE_TTL {
                    return installed;
                }
            }
        }
        let installed = probe(provider);
        if let Ok(mut cache) = self.desktop_cache.lock() {
            cache.insert(provider, (now, installed));
        }
        installed
    }
}

/// Whether `entries` (macOS application folders, Windows desktop executable
/// paths, or folders containing them) includes `provider`'s desktop app.
pub(crate) fn desktop_in(entries: &[PathBuf], provider: Provider) -> bool {
    let (bundles, executables): (&[&str], &[&str]) = match provider {
        Provider::Gemini => (&["Gemini.app"], &[]),
        Provider::Claude => (&["Claude.app"], &["Claude.exe"]),
        Provider::Codex => (&["Codex.app", "ChatGPT.app"], &["Codex.exe", "ChatGPT.exe"]),
        Provider::Antigravity => (
            &["Antigravity.app", "Antigravity IDE.app"],
            &["Antigravity.exe", "Antigravity IDE.exe"],
        ),
        Provider::DeepSeek => (
            &["DeepSeek Harness.app"],
            &["DeepSeek Harness.exe", "DSH NEXT.exe"],
        ),
        Provider::Cursor
        | Provider::Trae
        | Provider::WorkBuddy
        | Provider::ZCode
        | Provider::Qoder
        | Provider::Kimi
        | Provider::Pi
        | Provider::OpenCode => return false,
    };
    entries.iter().any(|entry| {
        if entry.is_file() {
            return entry
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| executables.iter().any(|exe| name.eq_ignore_ascii_case(exe)));
        }
        if !entry.is_dir() {
            return false;
        }
        (provider == Provider::Claude
            && entry
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("Claude_pzs8sxrjxfjjc")))
            || bundles.iter().any(|bundle| entry.join(bundle).is_dir())
            || executables.iter().any(|exe| entry.join(exe).is_file())
    })
}

/// A JSON file under 1 MiB, or null when it is missing, larger or not JSON.
pub(super) fn read_json(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .filter(|bytes| bytes.len() < 1024 * 1024)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests;
