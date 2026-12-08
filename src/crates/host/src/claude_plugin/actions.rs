//! Settings' buttons on Agent HUD's Claude Code plugin, and what the check
//! at launch reads of it: the one fix it offers, and whether the person
//! turned it off.
use super::{install, remove, status, take_out, ClaudePlugin, COMMAND_TIME};
use agent_hud_runtime::claude_plugin as plugin;
use serde_json::{json, Value};
use std::sync::PoisonError;
use tauri::Manager;

/// What the plugin's button does now (`status`'s `fix`), and whether the
/// person turned it off in Claude Code: for the check at launch.
pub(crate) fn standing(app: &tauri::AppHandle) -> (Option<String>, bool) {
    let state = app.state::<ClaudePlugin>();
    let _owner = state.owner.lock().unwrap_or_else(PoisonError::into_inner);
    let Ok(home) = agent_hud_runtime::home_directory() else {
        return (None, false);
    };
    let executable = super::super::client_cli::executable("claudeCode");
    let config = plugin::claude_config_directory(&home);
    let answer = status(
        &state.channel,
        &state.folder,
        executable.as_deref(),
        &config,
    );
    let fix = answer["fix"].as_str().map(str::to_owned);
    (fix, plugin::enabled(&config) == Some(false))
}

/// Runs one of Settings' actions on the plugin and answers its status.
pub(crate) fn act(app: &tauri::AppHandle, action: &str) -> Result<Value, String> {
    let state = app.state::<ClaudePlugin>();
    let _owner = state.owner.lock().unwrap_or_else(PoisonError::into_inner);
    let home = agent_hud_runtime::home_directory()?;
    let program = super::super::client_cli::program("claudeCode");
    let executable = program.as_ref().map(|program| program.path.clone());
    let config = plugin::claude_config_directory(&home);
    match action {
        "status" => {}
        "install" => install(
            &state.channel,
            &state.folder,
            executable.as_deref(),
            &config,
            &home,
        )?,
        "remove" => remove(&state.channel, executable.as_deref(), &config, &home)?,
        // Taken out and put in again from this build's files.
        "update" => {
            let claude = executable.as_deref();
            let claude = claude.ok_or("Claude Code's command line is not installed")?;
            take_out(claude, &config, &home)?;
            install(&state.channel, &state.folder, Some(claude), &config, &home)?;
        }
        // Turned on by the person, also where they turned it off.
        "enable" => {
            let claude = executable.as_deref();
            let claude = claude.ok_or("Claude Code's command line is not installed")?;
            let arguments = plugin::enable_arguments();
            super::super::client_cli::run_client(claude, &arguments, &home, COMMAND_TIME)?;
        }
        _ => return Err("Unknown plugin action".into()),
    }
    let mut answer = status(
        &state.channel,
        &state.folder,
        executable.as_deref(),
        &config,
    );
    // Where the Claude Code it runs came from: "app" for the copy the
    // Claude desktop app carries, when no other is installed.
    answer["source"] = json!(program.map(|program| program.source));
    Ok(answer)
}
