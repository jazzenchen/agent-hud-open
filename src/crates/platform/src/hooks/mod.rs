//! Public, per-user client callbacks. Constructing this owner neither installs
//! hooks nor starts a collector. Only an explicit configure(true) opens IPC.
use agent_hud_agents::HookEvent;
use agent_hud_core::requests::Requests;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

mod call_note;
mod callback;
mod clients;
pub(crate) use clients::unsupported_notice_on;
pub use clients::{launches_here, launches_on, os_name, system_name};
mod completion;
pub mod custom;
pub mod custom_bridge;
mod endpoint;
mod entry;
pub(crate) mod failures;
mod grok;
#[cfg(test)]
mod grok_tests;
#[cfg(test)]
mod hand_over_tests;
mod held;
mod inbox;
mod install;
mod inventory;
pub use inventory::paused;
pub mod mailbox;
mod statusline_install;
pub use statusline_install::AntigravityCliChange;
mod observers;
pub(crate) mod origins;
mod policy;
pub use observers::{apply_observer_plan, observer_plan, ObserverPlan};
mod reminders;
pub mod restarting;
mod reviewer;
pub(crate) mod rewake;
mod statusline;
mod switches;
mod transcript;
mod turn_log;
// The callback channel: a Unix socket, or a named pipe on Windows.
#[cfg(unix)]
#[path = "unix/mod.rs"]
mod transport;
#[cfg(windows)]
#[path = "windows.rs"]
mod transport;
pub use agent_hud_agents::hooks::{asks_again, setup_step};
pub use agent_hud_agents::windows_hook_handler;
use callback::wait_for_answer;

/// Where a permission hook names the client that asks, among the agent's
/// clients, for approving automatically (`switches::auto_approve_on`).
const CLIENT_KEY: &str = "agentHudClient";
pub(crate) use callback::{handed_event, settles_in_transcript};
pub use entry::{entry, handle_with_io};
pub use inbox::{note_turn, record_delivery, record_event, standing};
pub use install::{apply_plan, install_plans, InstallContext, InstallPlan};
pub(crate) use install::{target as settings_target, write_contents as write_settings};
pub use statusline::account_reports;

/// Session ids the HUD's own hook inbox still holds for `source`. Account
/// readers use this existing evidence to refuse logs of unknown sessions.
pub fn known_sessions(data: &Path, source: &str) -> Vec<String> {
    let now = now_ms();
    let mut ids = std::collections::BTreeSet::new();
    let Ok(entries) = std::fs::read_dir(data.join("hooks/inbox")) else {
        return Vec::new();
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if !inbox::is_record(&path) {
            continue;
        }
        let Some((event, _)) = inbox::read(&path) else {
            continue;
        };
        if event.source == source && inbox::valid(&event, now) && !event.session_id.is_empty() {
            ids.insert(event.session_id);
        }
    }
    ids.into_iter().collect()
}

pub const PAYLOAD_LIMIT: usize = 1024 * 1024;
pub type Wake = Arc<dyn Fn() + Send + Sync>;

pub fn socket_path(data: &Path) -> PathBuf {
    data.join("hooks/callback.sock")
}

pub struct Hooks {
    data: PathBuf,
    clients: clients::Clients,
    requests: Requests,
    reminders: reminders::Reminders,
    inbox: inbox::Inbox,
    wake: Wake,
    waker: Arc<Mutex<Wake>>,
    observers: Option<observers::Observers>,
    antigravity: Option<crate::clients::antigravity::permissions::Observer>,
    deepseek: Option<crate::clients::deepseek::questions::Observer>,
    deepseek_plugin: Option<crate::deepseek_plugin::asks::Observer>,
    server: Option<transport::Server>,
    custom_bridge: Arc<custom_bridge::BridgeHub>,
    custom_bridge_server: Option<custom_bridge::Server>,
    local_agents: Arc<custom_bridge::LocalAgentManager>,
}
impl Hooks {
    /// Creates a disabled owner. Runtime owns this alongside its existing core.
    pub fn start(data: PathBuf, requests: Requests, wake: Wake) -> Result<Self, String> {
        let waker = Arc::new(Mutex::new(wake));
        let relay = waker.clone();
        let wake: Wake = Arc::new(move || {
            let wake = relay.lock().unwrap_or_else(PoisonError::into_inner).clone();
            wake();
        });
        let inbox = inbox::Inbox::new(&data, wake.clone())?;
        let agents_dir = crate::os::home_dir()
            .map(|home| custom_bridge::LocalAgentManager::default_agents_dir(&home))
            .unwrap_or_else(|_| data.join("agents"));
        let local_agents = custom_bridge::LocalAgentManager::new(agents_dir, data.clone());
        Ok(Self {
            observers: None,
            antigravity: None,
            deepseek: None,
            deepseek_plugin: None,
            clients: clients::Clients::with_channel(data.join("hook-channel")),
            custom_bridge: custom_bridge::BridgeHub::with_data(data.clone()),
            data,
            requests,
            reminders: reminders::Reminders::default(),
            inbox,
            wake,
            waker,
            server: None,
            custom_bridge_server: None,
            local_agents,
        })
    }
    /// Explicit live-host discovery; isolated with_sources runtimes never call this.
    pub fn observe_local_clients(&mut self) -> Result<(), String> {
        self.observe_clients_at(crate::os::home_dir()?, std::env::vars().collect());
        Ok(())
    }
    pub fn observe_clients_at(
        &mut self,
        home: PathBuf,
        environment: std::collections::HashMap<String, String>,
    ) {
        self.observers = Some(observers::Observers::new(
            &home,
            &environment,
            self.wake.clone(),
        ));
    }
    pub fn delegate_owner(&mut self, context: InstallContext) -> Result<(), String> {
        self.clients.delegate(context)
    }
    /// The clients whose opt-in approval hooks the user turned on.
    pub fn opted_in(&self) -> Vec<String> {
        self.clients.opted_in().to_vec()
    }
    /// Only an explicit preference action, or the saved preference at
    /// delegation, changes the list. While client hooks are in, a changed
    /// client's opt-in hooks go in or come out at once; on an error nothing
    /// changed.
    pub fn set_opted_in(&mut self, sources: Vec<String>) -> Result<(), String> {
        self.clients.set_opted_in(sources)
    }
    /// Brings one client's hooks up to this copy when the user asks, the
    /// ones its client keeps until they are reviewed included.
    pub fn update_client(&mut self, source: &str) -> Result<(), String> {
        self.clients.update(source)
    }
    /// Re-read the files after external edits, without restarting the receiver.
    /// Regular snapshot reads continue to use the last result.
    pub fn recheck_configuration(&mut self, active: &[&str]) -> serde_json::Value {
        if let Err(error) = self.clients.recheck(active) {
            return serde_json::json!({"installable":false,"notice":error,"clients":[]});
        }
        self.status(true)
    }
    pub fn status(&self, desired: bool) -> serde_json::Value {
        self.clients.status(self.is_listening(), desired)
    }
    pub fn antigravity_cli_status(&self) -> serde_json::Value {
        statusline_install::status(self.clients.context())
    }
    /// Only an explicit source-setting Save action changes CLI configuration.
    /// Roll back the returned transaction if saving core preferences fails.
    pub fn set_antigravity_cli_accounts(
        &self,
        previous: &[PathBuf],
        next: &[PathBuf],
    ) -> Result<AntigravityCliChange, String> {
        statusline_install::set_accounts(self.clients.context(), &self.data, previous, next)
    }
    /// Only an explicit preference action installs/uninstalls client adapters.
    /// Process shutdown calls configure(false), leaving the next launch's hooks in place.
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), String> {
        if enabled {
            let previous = self.is_listening();
            self.configure(true)?;
            // A client left out is only named in the status; this undoes the listener when no client can go in.
            if let Err(error) = self.clients.install(true) {
                if !previous {
                    let _ = self.configure(false);
                }
                return Err(error);
            }
            Ok(())
        } else {
            let installed = self.clients.install(false);
            self.configure(false)?;
            // A host without a delegated owner may always stop its listener.
            if self.clients.status(false, false)["installable"] == true {
                installed?;
            }
            Ok(())
        }
    }
    /// Starts or stops what reads a client's requests through a route the
    /// person turns on (`agents::access::route`), as the routes are now.
    pub fn follow_routes(&mut self) -> Result<(), String> {
        match self.is_listening() {
            true => self.observe_antigravity(agent_hud_agents::access::Access::BUILT_IN),
            false => Ok(()),
        }
    }
    /// The observer reads and answers through the local service alone, so it
    /// runs only while `access` opens both.
    fn observe_antigravity(
        &mut self,
        access: agent_hud_agents::access::Access,
    ) -> Result<(), String> {
        use agent_hud_agents::{access::Use, antigravity};
        let open = [Use::Requests, Use::LocalService].iter().all(|what| {
            let agent = antigravity::AGENT.id;
            access.closed_for_all(agent, *what).is_none()
        });
        if !open || !crate::clients::runs(&antigravity::LOCAL_SERVICE) {
            self.antigravity.take();
        } else if self.antigravity.is_none() {
            self.antigravity = Some(crate::clients::antigravity::permissions::Observer::start(
                self.requests.clone(),
            )?);
        }
        Ok(())
    }
    pub fn configure(&mut self, enabled: bool) -> Result<(), String> {
        if !enabled {
            self.antigravity.take();
            self.deepseek.take();
            self.deepseek_plugin.take();
            self.server.take();
            return Ok(());
        }
        if self.is_listening() {
            return Ok(());
        }
        self.server.take();
        let server = transport::Server::start(
            &self.data,
            self.requests.clone(),
            self.wake.clone(),
            self.reminders.clone(),
        )?;
        // Each client's native channel starts only where its descriptor
        // says it runs.
        use crate::clients::{self, deepseek};
        use agent_hud_agents as agents;
        self.observe_antigravity(agents::access::Access::BUILT_IN)?;
        if clients::runs(&agents::deepseek::QUESTIONS) {
            self.deepseek = Some(deepseek::questions::Observer::start(
                self.requests.clone(),
                self.wake.clone(),
            )?);
        }
        if clients::runs(&agents::deepseek::PLUGIN) {
            use crate::deepseek_plugin::{asks, channel_directory, DeepSeekChannel};
            self.deepseek_plugin = Some(asks::Observer::start(
                DeepSeekChannel::new(channel_directory(&self.data)),
                self.requests.clone(),
                self.wake.clone(),
            )?);
        }
        self.server = Some(server);
        if let Err(error) = self.start_custom_bridge() {
            eprintln!("Agent HUD custom bridge: {error}");
        }
        // Listening: a restart that announced this app is done.
        restarting::clear(&self.data);
        Ok(())
    }
    pub fn is_listening(&self) -> bool {
        self.server
            .as_ref()
            .is_some_and(transport::Server::is_listening)
    }
    pub fn drain_events(&mut self) -> Vec<HookEvent> {
        let mut events = self.inbox.drain();
        events.append(
            &mut self
                .reminders
                .reports
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        if let Some(observers) = &mut self.observers {
            events.extend(observers.drain());
        }
        for event in &events {
            if let Some(path) = event
                .data
                .get("transcriptPath")
                .and_then(serde_json::Value::as_str)
            {
                let flag = match event.kind.as_str() {
                    "origin" | "thread" => "--session-origin-hook",
                    "attention" => "--attention-hook",
                    "compaction" => "--compaction-hook",
                    "completion" => "--completion-hook",
                    _ => continue,
                };
                self.reminders.record(
                    &event.source,
                    flag,
                    &serde_json::json!({"transcript_path":path}),
                );
            }
        }
        events.sort_by_key(|event| event.at_ms);
        events
    }
    pub fn drain_log_reminders(&self) -> Vec<PathBuf> {
        self.reminders.drain()
    }
    pub fn requests(&self) -> Requests {
        self.requests.clone()
    }
    pub fn set_waker(&self, wake: Wake) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = wake;
    }
    pub fn data_dir(&self) -> &Path {
        &self.data
    }
    pub fn custom_bridge(&self) -> Arc<custom_bridge::BridgeHub> {
        Arc::clone(&self.custom_bridge)
    }
    pub fn local_agents(&self) -> Arc<custom_bridge::LocalAgentManager> {
        Arc::clone(&self.local_agents)
    }
    pub fn start_custom_bridge(&mut self) -> Result<(), String> {
        if self
            .custom_bridge_server
            .as_ref()
            .is_some_and(custom_bridge::Server::is_listening)
        {
            return Ok(());
        }
        self.custom_bridge_server = Some(custom_bridge::Server::start(
            &self.data,
            Arc::clone(&self.custom_bridge),
            self.reminders.clone(),
            self.wake.clone(),
        )?);
        Ok(())
    }
    pub fn stop_custom_bridge(&mut self) {
        self.local_agents.stop_all();
        self.custom_bridge_server.take();
    }
    pub fn stop(&mut self) {
        self.stop_custom_bridge();
        let _ = self.configure(false);
    }
}
impl Drop for Hooks {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(test)]
mod route_tests {
    use super::*;
    use agent_hud_agents::access::Access;
    use agent_hud_agents::antigravity::{routes, LOCAL_SERVICE};

    /// The observer's own calls read the saved routes, none of which is on
    /// in a test, so it looks for no language server.
    #[test]
    fn antigravitys_observer_runs_on_its_language_servers_route_alone() {
        let data = tempfile::tempdir().unwrap();
        let mut hooks = Hooks::start(
            data.path().join("data"),
            Requests::default(),
            Arc::new(|| {}),
        )
        .unwrap();
        let runs = crate::clients::runs(&LOCAL_SERVICE);
        for (route, observes) in [
            (None, false),
            (Some(&routes::LANGUAGE_SERVER), runs),
            (Some(&routes::AGY), false),
            (Some(&routes::LANGUAGE_SERVER), runs),
            (None, false),
        ] {
            hooks
                .observe_antigravity(Access::with_route(route))
                .unwrap();
            assert_eq!(hooks.antigravity.is_some(), observes, "{route:?}");
        }
        // Not listening, it starts nothing whatever the routes are.
        hooks.follow_routes().unwrap();
        assert!(hooks.antigravity.is_none());
    }
}
