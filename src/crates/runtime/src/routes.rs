//! The route the person turned on for an agent (agents `access::route`),
//! from the saved choice to everything that follows it.
use crate::Runtime;
use agent_hud_core::AgentHudCore;
use agent_hud_platform::{
    client_features, clients,
    delivery::{self, route},
};
use serde_json::{json, Value};
use std::sync::PoisonError;

/// Has every check read the saved choices, stops what another route kept,
/// and lists what each client can do now.
pub(crate) fn follow(core: &mut AgentHudCore) {
    // First, so that nothing more starts on the other route.
    route::follow(core.agent_routes());
    clients::antigravity::service::follow_routes();
    core.set_client_features(
        client_features::client_features(),
        client_features::closed_features(),
    );
}

fn asked(params: &Value) -> Result<&'static route::Route, String> {
    params["agent"]
        .as_str()
        .zip(params["route"].as_str())
        .and_then(|(agent, id)| route::find(agent, id))
        .ok_or_else(|| "This agent has no such route".into())
}

/// What turning a route on says first, with the version that stands for it,
/// and whether the command line it runs is installed.
pub(crate) fn notice(params: &Value) -> Result<Value, String> {
    let route = asked(params)?;
    Ok(json!({"version": route.version, "parts": (route.notice)(), "program": program_of(route)}))
}

/// Whether the command line a route runs is installed, looked for now, so
/// Settings can say so as soon as it is: null for a route that runs none.
pub(crate) fn program(params: &Value) -> Result<Value, String> {
    asked(params).map(program_of)
}

/// Only whether it was found, never where: the path names the person.
fn program_of(route: &route::Route) -> Value {
    if (route.agent, route.id) != ("antigravity", "agy") {
        return Value::Null;
    }
    let found = crate::home_directory()
        .ok()
        .and_then(|home| delivery::installed_agy(&delivery::StartConfig::find(&home)))
        .is_some();
    json!({"name": "agy", "found": found, "install": "https://antigravity.google/docs/cli/install"})
}

impl Runtime {
    /// Puts an agent on a route (`agent`, `route`, and `notice`, the version
    /// of the notice the person agreed to), or turns its route off (`route`
    /// null). It is no request: only the host's Settings window leads here,
    /// so neither an agent's tool, the engine's own transport, a phone nor a
    /// web page does. Answers with the snapshot.
    pub fn set_agent_route(&mut self, params: &Value) -> Result<Value, String> {
        if self.is_demo() {
            return Err(crate::l10n::tr("The demo leaves this setting alone."));
        }
        let agent = params["agent"].as_str().ok_or("Agent is required")?;
        let route = match &params["route"] {
            Value::Null => None,
            Value::String(id) => Some(id.as_str()),
            _ => return Err("Route must be a name or null".into()),
        };
        self.core
            .set_agent_route(agent, route, params["notice"].as_u64())?;
        self.follow_routes()?;
        let result = self.core.request("request_snapshot", json!({}))?;
        Ok(self.decorate_snapshot(result, true))
    }

    /// Follows the saved choices when they changed, here or in another copy
    /// of the app.
    pub(crate) fn follow_routes(&mut self) -> Result<(), String> {
        if route::all_on() == self.core.agent_routes() {
            return Ok(());
        }
        follow(&mut self.core);
        self.hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .follow_routes()
    }
}
