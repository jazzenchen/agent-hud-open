//! HUD tools the person turned off or took out of a client: read, and
//! turned on again only by Settings' button.
use super::{entry, installed_somewhere, of_agent, Clients};
use agent_hud_runtime::hud_tools::{Client, Places};
use std::sync::PoisonError;
use tauri::Manager;

/// Whether the person turned Agent HUD's server off in `client`'s own
/// settings: nothing at launch turns it on again.
pub(super) fn off(client: Client, places: &Places) -> bool {
    let codex = entry::file(Client::Codex, places);
    client.turned_off(places, codex.as_deref())
}

/// Whether the person turned the HUD tools off in `agent`'s own settings.
pub(crate) fn turned_off(app: &tauri::AppHandle, agent: &str) -> bool {
    let Ok(client) = of_agent(agent) else {
        return false;
    };
    let owner = app.state::<Clients>();
    let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    let Ok(home) = agent_hud_runtime::home_directory() else {
        return false;
    };
    off(client, &Places::current(&home))
}

/// Turns the HUD tools the person turned off in `agent` on again: only from
/// the button in Settings.
pub(crate) fn turn_on(app: &tauri::AppHandle, agent: &str) -> Result<(), String> {
    let client = of_agent(agent)?;
    let owner = app.state::<Clients>();
    let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    let places = Places::current(&agent_hud_runtime::home_directory()?);
    let executable = app
        .state::<super::super::HostOptions>()
        .canonical_executable
        .clone()
        .ok_or("Only the installed Agent HUD can change a client's settings")?;
    let codex = entry::file(Client::Codex, &places);
    client
        .turn_on(&places, codex.as_deref(), &executable)
        .map(|_| ())
}

/// Whether `agent` lists Agent HUD's server now, in any place it reads.
pub(crate) fn listed(app: &tauri::AppHandle, agent: &str) -> bool {
    let Ok(client) = of_agent(agent) else {
        return false;
    };
    let owner = app.state::<Clients>();
    let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    agent_hud_runtime::home_directory()
        .is_ok_and(|home| installed_somewhere(client, &Places::current(&home)))
}
