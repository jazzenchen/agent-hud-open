//! Each client's switch, and the clients Settings lists. An agent split into
//! clients (`agents::split`) is turned on and off per client: a client that is
//! off shows no sessions and asks nothing, and the agent's account and other
//! data are read while any of its clients is on.
use super::*;
use agent_hud_agents::{split, switches};

/// What used to be switches and is now always on (owner, 2026-12-05):
/// Agent HUD's hooks in every client, the HUD tools, and answering requests
/// in the HUD and on a phone, for every client, live status, and Claude
/// Code's own two switches for answers and messages and DeepSeek Harness's
/// for messages. Messages between
/// agents go by each brand's own rule (agents `brand::agents`). A saved or newly set `false` is kept nowhere: whatever reads the
/// settings reads these as on.
pub(crate) fn always_on(settings: &mut Value) {
    for key in [
        "clientHooks",
        "hudTools",
        "answerInHud",
        "liveStatus",
        "claudeAnswers",
        "claudeMessages",
        "deepseekMessages",
    ] {
        settings[key] = Value::Bool(true);
    }
    settings["answerOff"] = json!([]);
}

impl AgentHudCore {
    pub fn client_hooks_enabled(&self) -> bool {
        self.settings["clientHooks"] == true
    }

    /// The clients whose opt-in approval hook the user turned on
    /// (`optInApprovals`); it goes in while client hooks are on.
    pub fn opt_in_approvals(&self) -> Vec<String> {
        self.settings["optInApprovals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| crate::settings::opts_in(id))
            .map(str::to_owned)
            .collect()
    }

    /// Whether the client with this id is on (`split::is_on`).
    pub(crate) fn client_on(&self, id: &str) -> bool {
        split::is_on(id, &|key| self.enabled.get(key).copied())
    }

    /// Whether the client a session of `source` belongs to is on, by the
    /// client its log names.
    pub(crate) fn log_on(&self, source: &str, client: Option<&str>) -> bool {
        self.client_on(split::of_log(source, client))
    }

    /// Whether any client of an agent is on, so its data is read.
    pub fn agent_on(&self, agent: &str) -> bool {
        split::agent_on(agent, &|key| self.enabled.get(key).copied())
    }

    /// Turns one client on or off, the other clients of its agent keeping what
    /// they show; whether anything changed.
    pub(crate) fn set_client(&mut self, id: &str, on: bool) -> bool {
        if self.client_on(id) == on {
            return false;
        }
        for (other, value) in split::settle(id, &|key| self.enabled.get(key).copied()) {
            self.enabled.insert(other.into(), value);
        }
        self.enabled.insert(id.into(), on);
        true
    }

    /// Whether requests from a session of `source` are answered in the HUD:
    /// answering is on for the session's client, by its own page or by the
    /// switch for every agent (`agents::switches`). A session whose client is
    /// unknown is answered here while any client of its agent is.
    pub(crate) fn answers_on(&self, source: &str, client: Option<&str>) -> bool {
        let on = |id: &str| switches::ANSWER.on_for(&self.settings, id);
        match client {
            Some(id) => on(id),
            None => split::ids(source).into_iter().any(on),
        }
    }

    /// The requests the HUD shows: those of clients whose requests it answers,
    /// each by the client its session belongs to, and those only the HUD can
    /// answer (`hudOnly`), whatever the switches say.
    pub(super) fn answered_here(&self, requests: Vec<Value>, sessions: &[Value]) -> Vec<Value> {
        requests
            .into_iter()
            .filter(|request| {
                let source = request["source"].as_str().unwrap_or_default();
                let client = sessions
                    .iter()
                    .find(|session| {
                        session["id"] == request["sessionId"] && session["source"] == source
                    })
                    .and_then(|session| session["clientId"].as_str());
                request["hudOnly"] == true || self.answers_on(source, client)
            })
            .collect()
    }

    /// Every client, in the agents' order: its agent, its vendor's group,
    /// whether it was found here and whether it is on. A session client needs
    /// evidence of its own. A provider's quota can come from another client.
    pub(super) fn client_rows(&self, providers: &[Value], at: i64) -> Vec<Value> {
        let spends = self.client_spends(at);
        let observed = self
            .usage_projection
            .as_ref()
            .map(|projection| &projection.observed_clients);
        let local = |id: &str, discovery: &[ProviderDiscovery]| {
            observed.is_some_and(|ids| ids.contains(id))
                || discovery
                    .iter()
                    .any(|found| found.id == id && found.local_client())
        };
        let mut rows = Vec::new();
        for agent in agent_hud_agents::ALL {
            let (group, group_name) = split::vendor(agent.id);
            let row = |id: &str, name: &str, detected: bool| json!({"id":id,"agent":agent.id,"name":name,"group":group,"groupName":group_name,"detected":detected,"enabled":self.client_on(id),"features":self.client_features.get(id).cloned().unwrap_or_default(),"closedFeatures":self.closed_feature_reasons(id),"spends":spends.get(id).map(|spends| spends.json())});
            let family = split::family(agent.id);
            if family.is_empty() {
                let detected = if agent.sessions.is_some() {
                    local(agent.id, &self.discovery)
                } else {
                    providers
                        .iter()
                        .any(|provider| provider["id"] == agent.id && provider["detected"] == true)
                };
                rows.push(row(agent.id, agent.name, detected));
                continue;
            }
            for client in family {
                rows.push(row(
                    client.id,
                    client.name,
                    local(client.id, &self.client_discovery),
                ));
            }
        }
        rows
    }
}

/// A session row's client: the name it shows, the client whose switches it
/// follows, and the surface it runs in as its log tells (the presentation
/// adds what its hooks report).
pub(crate) fn name_client(session: &mut Value, source: &str, client: Option<&str>) {
    if let Some(name) = crate::naming::clients::client_name(source, client) {
        session["client"] = json!(name);
    }
    session["clientId"] = json!(split::of_log(source, client));
    session["surface"] = json!(crate::naming::surfaces::of_session(source, client, None).tag());
}
