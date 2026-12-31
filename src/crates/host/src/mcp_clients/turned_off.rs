//! A client-side disable is reversed only by the Enable button in Settings.
use super::{entry, of_agent, Clients};
use agent_hud_runtime::hud_tools::{Client, Places};
use std::sync::PoisonError;
use tauri::Manager;

/// Whether the person turned Agent HUD's server off in `client`'s own
/// settings: nothing at launch turns it on again.
pub(super) fn off(client: Client, places: &Places) -> bool {
    let codex = entry::file(Client::Codex, places);
    client.turned_off(places, codex.as_deref())
}

/// Turns the HUD tools the person turned off in `agent` on again: only from
/// the button in Settings.
pub(crate) fn turn_on(app: &tauri::AppHandle, agent: &str) -> Result<(), String> {
    let client = of_agent(agent)?;
    let owner = app.state::<Clients>();
    let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    let places = Places::current(&agent_hud_runtime::home_directory()?);
    let options = app.state::<super::super::HostOptions>();
    let executable = super::setup_path(&options)?;
    let codex = entry::file(Client::Codex, &places);
    client
        .turn_on(&places, codex.as_deref(), executable)
        .map(|_| ())
}
