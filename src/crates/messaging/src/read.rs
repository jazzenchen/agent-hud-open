//! One read owns its settings and shared client handles. It cannot access
//! the journal, in-flight deliveries, reply waiters or held messages.
use super::*;

pub struct Read {
    view: Discovery,
    query: Query,
    arguments: Value,
}

enum Query {
    Sessions(Option<Caller>),
    Models,
}

pub(super) struct Discovery {
    pub preferences: Preferences,
    pub places: Places,
    pub clients: Arc<LocalClients>,
    pub starts: Arc<SessionStarts>,
    pub drivers: Arc<SessionDrivers>,
    pub extra_cache: Arc<ExtraCache>,
    pub custom_bridge: Option<Arc<agent_hud_platform::hooks::custom_bridge::BridgeHub>>,
}

impl Messaging {
    pub(super) fn prepare_read(&self, name: &str, params: &Value, host: &Host<'_>) -> Option<Read> {
        let query = match name {
            "list_sessions"
                if self.preferences.enabled || host.snapshot["settings"]["hudTools"] == true =>
            {
                Query::Sessions(serde_json::from_value(params["caller"].clone()).ok())
            }
            "list_models" if self.preferences.enabled => Query::Models,
            _ => return None,
        };
        Some(Read {
            view: Discovery {
                preferences: self.preferences.clone(),
                clients: self.clients.clone(),
                starts: self.starts.clone(),
                drivers: self.drivers.clone(),
                places: self.places.clone(),
                extra_cache: self.extra_cache.clone(),
                custom_bridge: self.custom_bridge.clone(),
            },
            query,
            arguments: params["arguments"].clone(),
        })
    }
}

impl Read {
    pub fn run(self, host: &Host<'_>) -> Result<Value> {
        let view = self.view;
        match self.query {
            Query::Models => view.models(&self.arguments, language(host.snapshot)),
            Query::Sessions(caller) => {
                let extras = if view.preferences.enabled {
                    extras::live(&view.clients, &view.places, &view.extra_cache, host)
                } else {
                    Vec::new()
                };
                let caller =
                    caller.map(|c| extras::canonical(&view.clients, host.snapshot, &extras, c));
                view.list(caller.as_ref(), &self.arguments, host, &extras)
            }
        }
    }
}

impl Discovery {
    pub(crate) fn custom_bridge_sendable(&self, client: &str) -> bool {
        client.starts_with("custom-")
            && self
                .custom_bridge
                .as_ref()
                .and_then(|hub| hub.agent_info(client))
                .is_some_and(|info| info.capabilities.send)
    }
}

impl Routes for Messaging {
    fn clients(&self) -> &LocalClients {
        &self.clients
    }
    fn places(&self) -> &Places {
        &self.places
    }
    fn preferences(&self) -> &Preferences {
        &self.preferences
    }
}

impl Routes for Discovery {
    fn clients(&self) -> &LocalClients {
        &self.clients
    }
    fn places(&self) -> &Places {
        &self.places
    }
    fn preferences(&self) -> &Preferences {
        &self.preferences
    }
}
