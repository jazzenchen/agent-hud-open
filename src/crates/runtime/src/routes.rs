//! The switches the person turned on for an agent's ways, from the saved
//! choice to everything that follows it, and Settings' rows of what is on
//! this computer.
use crate::Runtime;
use agent_hud_core::AgentHudCore;
use agent_hud_platform::{client_features, clients, delivery::route, installs};
use serde_json::{json, Value};
use std::sync::PoisonError;

/// Has every check read the saved choices, stops what another route kept,
/// and lists what each client can do now.
pub(crate) fn follow(core: &mut AgentHudCore) {
    agent_hud_platform::brand::follow_switches(core.agent_switches());
    agent_hud_platform::brand::follow_engines(core.agent_engines());
    // First, so that nothing more starts on the other route.
    route::follow(core.agent_routes());
    clients::antigravity::service::follow_routes();
    core.set_client_features(
        client_features::client_features(),
        client_features::closed_features(),
    );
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

/// Settings → Agents' rows by the brands (`brand::rows`): each brand's
/// engines with the install record's line for each, the way each thing
/// goes now, its switches and what Agent HUD puts into it. `versions`,
/// `versions` asks each found command line its version; `known` lists the
/// engines the caller knows to be here by their sessions; `recheck` looks
/// again first. For Settings on this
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
        chosen: &brand::chosen,
    };
    serde_json::to_value(brand::rows::rows(&here, &|_, _| true)).map_err(|error| error.to_string())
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
        let sharing = id == agent_hud_platform::delivery::CODEX_SHARING.id;
        let previous = sharing
            && agent_hud_platform::brand::switched_on(&agent_hud_platform::delivery::CODEX_SHARING);
        if sharing {
            agent_hud_platform::delivery::configure_codex_sharing(on)?;
        }
        if let Err(error) = self.core.set_agent_switch(id, on) {
            if sharing {
                agent_hud_platform::delivery::configure_codex_sharing(previous)?;
            }
            return Err(error);
        }
        // A switch may turn a way on or off: everything that follows the
        // ways in use takes it at once.
        self.follow_routes()?;
        let result = self.core.request("request_snapshot", json!({}))?;
        Ok(self.decorate_snapshot(result, true))
    }

    /// Saves the engine the person chose for a brand (`brand`, and
    /// `choice`: "smart", "desktop", "ide" or "cli"). Like a switch, it is
    /// no request: only the host's Settings window leads here. It takes
    /// effect at once. Answers with the snapshot.
    pub fn set_agent_engine(&mut self, params: &Value) -> Result<Value, String> {
        if self.is_demo() {
            return Err(crate::l10n::tr("The demo leaves this setting alone."));
        }
        let brand = params["brand"].as_str().ok_or("Agent is required")?;
        let choice = params["choice"].as_str().ok_or("Choice is required")?;
        self.core.set_agent_engine(brand, choice)?;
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
        agent_hud_platform::brand::follow_switches(self.core.agent_switches());
        agent_hud_platform::brand::follow_engines(self.core.agent_engines());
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
