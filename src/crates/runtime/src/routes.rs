//! The route the person turned on for an agent (agents `access::route`),
//! from the saved choice to everything that follows it.
use crate::Runtime;
use agent_hud_core::AgentHudCore;
use agent_hud_platform::{
    client_features, clients,
    delivery::{self, route},
    installs,
};
use serde_json::{json, Value};
use std::sync::PoisonError;

/// Has every check read the saved choices, stops what another route kept,
/// and lists what each client can do now.
pub(crate) fn follow(core: &mut AgentHudCore) {
    agent_hud_platform::brand::follow_switches(core.agent_switches(), core.agents_earlier());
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

/// Only whether it was found, never where: the path names the person, and
/// this answers every transport. Settings on this computer asks
/// [`program_detail`] for the rest.
fn program_of(route: &route::Route) -> Value {
    if (route.agent, route.id) != ("antigravity", "agy") {
        return Value::Null;
    }
    let found = crate::home_directory()
        .ok()
        .and_then(|home| delivery::installed_agy(&delivery::StartConfig::find(&home)))
        .is_some();
    json!({"name": "agy", "found": found, "install": AGY_INSTALL})
}

const AGY_INSTALL: &str = "https://antigravity.google/docs/cli/install";
/// The client whose command line the agy route runs.
const AGY_CLIENT: &str = "antigravity-cli";

/// What Settings on this computer shows of the command line a route runs:
/// the install record's line for it, with the path found and where it came
/// from, or every place looked at, and for a path set in Settings what a
/// check of it found and what was found elsewhere. `recheck` reads the shell's `PATH` again first. The host
/// calls this only for its Settings window; null for a route that runs no
/// command line.
pub fn program_detail(params: &Value) -> Result<Value, String> {
    let route = asked(params)?;
    if (route.agent, route.id) != ("antigravity", "agy") {
        return Ok(Value::Null);
    }
    if params["recheck"] == true {
        installs::refresh();
    }
    let install =
        installs::client_command_line(AGY_CLIENT).ok_or("User home directory unavailable")?;
    let mut answer = serde_json::to_value(&install).map_err(|error| error.to_string())?;
    answer["name"] = json!("agy");
    answer["install"] = json!(AGY_INSTALL);
    Ok(answer)
}

/// The notice of [`notice`], with [`program_detail`] as its program.
pub fn notice_detail(params: &Value) -> Result<Value, String> {
    let mut answer = notice(params)?;
    answer["program"] = program_detail(params)?;
    Ok(answer)
}

/// The install record: every end of every client on this computer, found
/// or not, with the places looked at. For Settings on this computer only.
pub fn install_record(params: &Value) -> Result<Value, String> {
    if params["recheck"] == true {
        installs::refresh();
    }
    let home = crate::home_directory()?;
    let env = std::env::vars().collect();
    serde_json::to_value(installs::record(&home, &env, false)).map_err(|error| error.to_string())
}

/// Settings → Agents' rows, one for each agent (`provider_rows`): its
/// clients with the install record's line for each, and what Agent HUD
/// does with it now. `versions` asks each found command line its version;
/// `known` lists the clients the caller knows to be here by their sessions.
/// For Settings on this computer only, as the install record is.
pub fn agent_rows(params: &Value) -> Result<Value, String> {
    if params["recheck"] == true {
        installs::refresh();
    }
    let home = crate::home_directory()?;
    let env = std::env::vars().collect();
    let record = installs::record(&home, &env, params["versions"] == true);
    let on = route::all_on();
    let known: Vec<&str> = params["known"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let rows = agent_hud_platform::provider_rows::rows(
        &record,
        agent_hud_platform::provider_rows::OS,
        &|route| on.contains(&route),
        &|id| known.contains(&id),
    );
    serde_json::to_value(rows).map_err(|error| error.to_string())
}

/// Settings → Agents' rows by the brands (`brand::rows`): each brand's
/// engines with the install record's line for each, the way each thing
/// goes now, its switches and what Agent HUD puts into it. `versions`,
/// `known` and `recheck` as for [`agent_rows`]. For Settings on this
/// computer only.
pub fn brand_rows(params: &Value) -> Result<Value, String> {
    use agent_hud_platform::brand;
    if params["recheck"] == true {
        installs::refresh();
    }
    let home = crate::home_directory()?;
    let env = std::env::vars().collect();
    let record = installs::record(&home, &env, params["versions"] == true);
    let known: Vec<&str> = params["known"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let here = brand::Here {
        os: brand::OS,
        record: &record,
        on: &brand::switched_on,
        known: &|id| known.contains(&id),
    };
    serde_json::to_value(brand::rows::rows(&here)).map_err(|error| error.to_string())
}

/// What Agent HUD puts into `brand`'s engines on this system.
pub fn brand_fittings(
    brand: &agent_hud_platform::brand::model::Brand,
) -> Vec<agent_hud_platform::brand::model::Fitting> {
    agent_hud_platform::brand::fittings(brand, agent_hud_platform::brand::OS)
}

/// The clients whose own account reading says they are not signed in, for
/// the install record's reminder. Only where the reading is the command
/// line's own state (Claude Code's and Codex's `signedOut`); a reading that
/// failed some other way, and an agent with several ends, name no one.
pub(crate) fn signed_out(accounts: &agent_hud_core::AccountProjection) -> Vec<String> {
    ["claude", "codex"]
        .into_iter()
        .filter(|id| {
            accounts.providers.get(*id).is_some_and(|reading| {
                reading["status"] == "error" && reading["failure"] == "signedOut"
            })
        })
        .map(str::to_owned)
        .collect()
}

impl Runtime {
    /// Puts an agent on a route (`agent`, `route`, and `notice`, the version
    /// of the notice the person agreed to), or turns its routes off (`route`
    /// null). With `on`, turns that one route on or off and leaves the
    /// agent's other routes as they are. It is no request: only the host's Settings window leads here,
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
        let notice = params["notice"].as_u64();
        match (&params["on"], route) {
            // One route on or off, the agent's others staying as they are.
            (Value::Bool(on), Some(route)) => {
                self.core.turn_agent_route(agent, route, *on, notice)?
            }
            (Value::Null, _) => self.core.set_agent_route(agent, route, notice)?,
            _ => return Err("on must be true or false, with a route".into()),
        }
        self.follow_routes()?;
        let result = self.core.request("request_snapshot", json!({}))?;
        Ok(self.decorate_snapshot(result, true))
    }

    /// Turns one of a brand's switches on or off (`id`, `on`): a way its
    /// vendor does not allow other programs. Like a route, it is no
    /// request: only the host's Settings window leads here. It takes effect
    /// at once. Answers with the snapshot.
    pub fn set_agent_switch(&mut self, params: &Value) -> Result<Value, String> {
        if self.is_demo() {
            return Err(crate::l10n::tr("The demo leaves this setting alone."));
        }
        let id = params["id"].as_str().ok_or("Switch is required")?;
        let on = params["on"].as_bool().ok_or("on must be true or false")?;
        self.core.set_agent_switch(id, on)?;
        // A switch may turn a way on or off: everything that follows the
        // ways in use takes it at once.
        self.follow_routes()?;
        let result = self.core.request("request_snapshot", json!({}))?;
        Ok(self.decorate_snapshot(result, true))
    }

    /// Saves where a client's command line is, or its application
    /// (`surface: "app"`), as the person wrote it in Settings (`client`,
    /// and `path`, null to forget it), whatever a check says, and looks for
    /// every client again with it. Like a route, it is no request: what it
    /// names is run, so only the host's Settings window leads here. Answers
    /// with the snapshot.
    pub fn set_program_path(&mut self, params: &Value) -> Result<Value, String> {
        if self.is_demo() {
            return Err(crate::l10n::tr("The demo leaves this setting alone."));
        }
        let client = params["client"].as_str().ok_or("Client is required")?;
        let path = match &params["path"] {
            Value::Null => None,
            Value::String(path) => Some(path.as_str()),
            _ => return Err("Path must be text or null".into()),
        };
        // `surface: "app"` sets where the client's desktop app or IDE is.
        match params["surface"].as_str() {
            Some("app") => self.core.set_application_path(client, path)?,
            None | Some("cli") => self.core.set_program_path(client, path)?,
            _ => return Err("Surface must be cli or app".into()),
        }
        self.follow_program_paths();
        let result = self.core.request("request_snapshot", json!({}))?;
        Ok(self.decorate_snapshot(result, true))
    }

    /// Has every lookup take the saved program paths, and Settings' client
    /// list say what is found with them.
    pub(crate) fn follow_program_paths(&mut self) {
        installs::set_program_paths(self.core.program_paths());
        installs::set_application_paths(self.core.application_paths());
        if self.discover_host {
            self.core
                .set_provider_discovery(self.platform.discover_providers());
            self.core
                .set_client_discovery(self.platform.discover_clients());
        }
    }

    /// Follows the saved choices when they changed, here or in another copy
    /// of the app.
    pub(crate) fn follow_routes(&mut self) -> Result<(), String> {
        agent_hud_platform::brand::follow_switches(
            self.core.agent_switches(),
            self.core.agents_earlier(),
        );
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
