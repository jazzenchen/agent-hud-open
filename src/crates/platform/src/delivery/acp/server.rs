//! Which sessions go to a client's ACP server while its local service is
//! open too: both of Antigravity's routes on.
use crate::delivery::*;
use agent_hud_agents::brand::Means;

impl LocalClients {
    /// The id carried by the CLI's prompt, not the session id. ACP clients
    /// that supply no prompt id continue to use the transcript.
    pub fn acp_turn(&self, provider: Provider, session: &str) -> Option<String> {
        let driver = self.acp.as_ref()?;
        let (agent, acp) = driver.driven(provider)?;
        driver.acp.turn_id(agent.id, (acp.server_session)(session))
    }
    pub fn acp_turns(&self, provider: Provider) -> Vec<(String, String)> {
        let Some(driver) = self.acp.as_ref() else {
            return vec![];
        };
        let Some((agent, acp)) = driver.driven(provider) else {
            return vec![];
        };
        driver
            .acp
            .turns(agent.id)
            .into_iter()
            .map(|(id, turn)| ((acp.session)(&id), turn))
            .collect()
    }

    pub(in crate::delivery) fn server_ready(&self, provider: Provider) -> bool {
        closed_entirely(self.access, provider, Use::CommandLine).is_none()
            && self.acp.as_ref().is_some_and(|acp| acp.ready(provider))
    }

    /// Whether `session` is one Agent HUD started with `provider`'s ACP
    /// server, which can take a message now, while the client's local
    /// service is open too (both of Antigravity's routes on). Such a session
    /// goes to the server it was started with, which is the only program
    /// that has it. External CLI sessions are routed separately.
    pub fn started_here(&self, provider: Provider, session: &str) -> bool {
        !provider.over_acp()
            && !self.to_started_alone(provider)
            && closed_entirely(self.access, provider, Use::CommandLine).is_none()
            && self
                .acp
                .as_ref()
                .is_some_and(|acp| acp.is_own(provider, session))
    }

    pub(in crate::delivery) fn grok_terminals(&self) -> std::collections::BTreeSet<String> {
        self.acp
            .as_ref()
            .map(|driver| grok::terminals(&driver.config))
            .unwrap_or_default()
            .into_keys()
            .map(|id| format!("grok:{id}"))
            .collect()
    }

    /// The shared client configuration supplies GROK_HOME even when no
    /// Grok CLI is installed. Build has its own service and session set.
    pub fn grok_build_online(&self) -> bool {
        self.acp
            .as_ref()
            .is_some_and(|driver| grok::build::available(&driver.config))
    }

    pub fn grok_build_session(&self, session: &str) -> bool {
        use agent_hud_agents::grok::build;
        let Some(id) = session.strip_prefix("cursor:").filter(|id| valid_uuid(id)) else {
            return false;
        };
        self.acp.as_ref().is_some_and(|driver| {
            build::hook_client(&grok::home(&driver.config), id) == build::CLIENT
                && grok::build::available(&driver.config)
        })
    }

    pub fn grok_build_models(&self, session: &str) -> Result<crate::delivery::models::Models> {
        let driver = self
            .acp
            .as_ref()
            .ok_or_else(|| Failure::Unavailable("Grok Build is not running".into()))?;
        grok::build::models(&driver.config, Some(session))
    }

    pub(in crate::delivery) fn send_grok_build(&self, request: &SendRequest) -> Result<String> {
        let driver = self
            .acp
            .as_ref()
            .ok_or_else(|| Failure::Unavailable("Grok Build is not running".into()))?;
        grok::build::send(&driver.config, request)
    }

    /// Prefer the original terminal's Stop hook during a live turn. An
    /// idle terminal and a terminal without hooks can both resume via ACP.
    pub fn grok_route(&self, session: &str) -> Option<Means> {
        let provider = Provider::Grok;
        let driver = self.acp.as_ref()?;
        let id = session.strip_prefix("grok:").filter(|id| valid_uuid(id))?;
        if self.grok_hook(session) {
            return Some(Means::Hooks);
        }
        (self.server_ready(provider)
            && (driver.running(provider, session)
                || driver.is_own(provider, session)
                || grok::history(&driver.config, id).is_some()))
        .then_some(Means::Acp)
    }

    pub(in crate::delivery) fn grok_hook(&self, session: &str) -> bool {
        let Some(driver) = self.acp.as_ref() else {
            return false;
        };
        let Some(id) = session.strip_prefix("grok:").filter(|id| valid_uuid(id)) else {
            return false;
        };
        let provider = Provider::Grok;
        if driver.running(provider, session)
            || !super::super::targets::hook_supported_on(provider, crate::os::OS)
        {
            return false;
        }
        let turn = crate::hooks::standing(self.data(), (provider.as_str(), session));
        turn.active_cli_process().is_some_and(|process| {
            grok::terminals(&driver.config)
                .get(id)
                .and_then(|pid| crate::os::process_stamp(*pid))
                .as_deref()
                == Some(process)
        })
    }

    /// Whether a message to `session` goes to `provider`'s ACP server: on
    /// its route alone, a managed start or a CLI-only conversation.
    pub fn to_server(&self, provider: Provider, session: &str) -> bool {
        !(provider == Provider::Grok && self.grok_hook(session))
            && !(provider == Provider::Antigravity && self.gemini_antigravity(session))
            && (self.to_started_alone(provider)
                || self.started_here(provider, session)
                || (provider == Provider::Antigravity
                    && self.external_cli(session)
                    && closed_entirely(self.access, provider, Use::CommandLine).is_none()))
    }
}
