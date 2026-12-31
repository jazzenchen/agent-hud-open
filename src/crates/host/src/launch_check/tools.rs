//! Check the client's configuration. Codex can be open without starting
//! the HUD MCP server. Its absence does not tell us whether the tools work.
use super::Outcome;
use crate::mcp_clients::{self, Registration};
use agent_hud_runtime::brand::model as brand;
use agent_hud_runtime::l10n::tr;

/// The HUD tools: one the person turned off in the client stays off.
pub(super) fn tools(app: &tauri::AppHandle, brand: &brand::Brand) -> Outcome {
    let outcome = match mcp_clients::ensure(app, brand.id) {
        Ok(Registration::Off) => return Outcome::Off(tr!(
            "The HUD tools are turned off in {{name}}. Agent HUD leaves them off until you turn them on.",
            name = brand.name
        )),
        Ok(Registration::Current) => Outcome::There,
        Ok(Registration::Added) => Outcome::Added,
        Err(error) => return Outcome::Failed(error),
    };
    // In Harness's settings, but Harness turned them off or could not load
    // them: its plugin says so from each running host.
    if brand.id == "deepseek" {
        let added = matches!(outcome, Outcome::Added);
        if let Some(note) = super::super::deepseek_plugin::tools_cut(app, added) {
            return Outcome::Cut(note);
        }
    }
    outcome
}
