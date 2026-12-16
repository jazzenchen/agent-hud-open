//! The HUD tools in an agent's client, for the check at launch: one the
//! person turned off stays off, one they took out after Agent HUD added it
//! stays out, and Codex's cut by an update on Windows is said, as is
//! DeepSeek Harness's, turned off or failed in a running Harness.
use super::Outcome;
use agent_hud_runtime::brand::model as brand;
use agent_hud_runtime::l10n::tr;

/// The HUD tools: one the person turned off in the client stays off.
pub(super) fn tools(app: &tauri::AppHandle, brand: &brand::Brand) -> Outcome {
    if super::super::mcp_clients::turned_off(app, brand.id) {
        return Outcome::Off(tr!(
            "The HUD tools are turned off in {{name}}. Agent HUD leaves them off until you turn them on.",
            name = brand.name
        ));
    }
    let added = added_tools();
    if added.contains(&brand.id.to_owned()) && !super::super::mcp_clients::listed(app, brand.id) {
        return Outcome::Removed(tr!(
            "The HUD tools were taken out of {{name}}. Agent HUD leaves them out until you add them again.",
            name = brand.name
        ));
    }
    let outcome = Outcome::of(super::super::mcp_clients::ensure(app, brand.id));
    if matches!(outcome, Outcome::There | Outcome::Added) {
        note_tools_added(brand.id);
    }
    if brand.id == "codex"
        && matches!(outcome, Outcome::There)
        && agent_hud_runtime::hud_tools::codex_tools_cut()
    {
        return Outcome::Cut(tr!("Agent HUD was updated while Codex was open, so Codex sessions open since then can't send messages until Codex starts its tools again: start a new Codex session, or restart Codex."));
    }
    // In Harness's settings, but Harness turned them off or could not load
    // them: its plugin says so from each running host.
    if brand.id == "deepseek" && matches!(outcome, Outcome::There | Outcome::Added) {
        let added = matches!(outcome, Outcome::Added);
        if let Some(note) = super::super::deepseek_plugin::tools_cut(app, added) {
            return Outcome::Cut(note);
        }
    }
    outcome
}

/// The file that lists the agents Agent HUD has had its HUD tools in, so
/// that one the person took them out of is not filled again at launch.
fn tools_record() -> Option<std::path::PathBuf> {
    agent_hud_runtime::local_tools_directory()
        .ok()
        .map(|folder| folder.join("hud-tools-added.json"))
}

fn added_tools() -> Vec<String> {
    let text = tools_record().and_then(|file| std::fs::read(file).ok());
    text.and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(super) fn note_tools_added(brand: &str) {
    let mut added = added_tools();
    if added.iter().any(|kept| kept == brand) {
        return;
    }
    added.push(brand.to_owned());
    if let (Some(file), Ok(bytes)) = (tools_record(), serde_json::to_vec(&added)) {
        let _ = std::fs::write(file, bytes);
    }
}
