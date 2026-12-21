//! What the host hands the core: its platform's name, what it found of each
//! client, the Claude desktop app's folders, whether it can return to a
//! Claude project, its way into a session, the conversation store and hook
//! events; and the requests it answers.
use super::*;

impl AgentHudCore {
    pub fn set_platform(&mut self, name: &str) {
        self.platform = name.to_owned();
    }

    pub fn set_provider_discovery(&mut self, discovery: Vec<ProviderDiscovery>) {
        self.discovery = discovery;
        self.sessions_checked = None;
        self.sessions_fingerprint = None;
        self.render.last = None;
    }

    /// What each client can do with Agent HUD (`live`, `answer`, `talk`,
    /// `tools`), by client id.
    pub fn set_client_features(
        &mut self,
        features: HashMap<String, Vec<String>>,
        closed: HashMap<String, Vec<(&'static str, agent_hud_agents::access::Why)>>,
    ) {
        self.client_features = features;
        self.closed_features = closed;
        // The last snapshot shows the ones before.
        self.render.last = None;
    }

    /// What was found of each client an agent is split into, apart from the
    /// agent (`agents::split`).
    pub fn set_client_discovery(&mut self, discovery: Vec<ProviderDiscovery>) {
        self.client_discovery = discovery;
        self.sessions_checked = None;
        self.sessions_fingerprint = None;
        self.render.last = None;
    }

    /// The Claude desktop app's data folders on this host, beyond the macOS default.
    pub fn set_claude_desktop_bases(&mut self, bases: Vec<PathBuf>) {
        self.own_lists.claude.set_bases(bases);
    }

    /// The lists agents keep of their sessions beside no folder of their
    /// logs (`agents::sessions::PLACES`), where this computer has them.
    pub fn set_own_list_places(&mut self, places: Vec<(PathBuf, &'static str)>) {
        self.own_lists.set_places(places);
    }

    /// Lets the host tell whether the processes Claude Code registers still
    /// run; without it, every registered process runs.
    pub fn set_claude_pids(
        &mut self,
        pids: std::sync::Arc<dyn agent_hud_agents::claude::processes::Pids>,
    ) {
        self.claude_desktop.processes.set_pids(pids);
    }

    /// Enable Project projection only when this host can return to its threads.
    pub fn set_claude_projects_supported(&mut self, supported: bool) {
        if self.claude_projects_supported != supported {
            self.claude_projects_supported = supported;
            self.projection_sources = self.projection_sources.wrapping_add(1);
            self.sessions_checked = None;
            self.render.last = None;
        }
    }

    pub fn requests(&self) -> requests::Requests {
        self.requests.clone()
    }

    /// The host's way to send words into a session as its user's next
    /// message, such as an extension's own channel; None leaves the
    /// Claude desktop app's questions to be answered in its window.
    pub fn set_session_replies(
        &mut self,
        replies: Option<std::sync::Arc<dyn replies::SessionReplies>>,
    ) {
        self.session_replies = replies;
    }

    /// The store that keeps conversations; from the next collection pass,
    /// each log read hands it what it holds of them.
    pub fn set_conversation_sink(&mut self, sink: Option<conversation_feed::Sink>) {
        self.conversation_sink = sink;
        self.conversation_positions = None;
        self.conversation_gaps.clear();
    }

    pub fn ingest_hook_events(&mut self, events: Vec<agent_hud_agents::HookEvent>) {
        // Where each session's calls go, kept for the reads of its log.
        if let Some(db) = &self.database {
            for event in events
                .iter()
                .filter(|event| event.kind == "origin" && event.data["endpoint"].is_object())
            {
                let _ = database::endpoints::record(
                    db,
                    &event.source,
                    &event.session_id,
                    &event.data["endpoint"],
                    event.at_ms,
                );
            }
        }
        let now = Utc::now().timestamp_millis();
        for event in events.iter().filter(|event| event.kind == "standard") {
            self.observe_custom(event, now);
        }
        self.hook_events.ingest(&events, now);
    }
}
