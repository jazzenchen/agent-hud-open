//! The check at launch: for every brand with an engine on this computer,
//! whether what Agent HUD puts into it (its hooks, its plugin, the HUD
//! tools) is there, adding what is missing, and one result the person is
//! shown in Settings → Agents. Nothing here is a setting: all of it goes in
//! by default (owner, 2026-12-05), into the brands that are on.
//!
//! The hooks go in when the app starts (`Runtime::delegate_hook_owner`);
//! this reads how that went. A plugin and the HUD tools go in here, through
//! the same owners the Settings buttons use.
use agent_hud_runtime::brand::model::{self as brand, Fitting};
use serde_json::{json, Value};
use std::sync::{Mutex, PoisonError};
use tauri::{Emitter, Manager};

/// The last check's result, as Settings shows it.
#[derive(Default)]
pub struct LaunchCheck(Mutex<Option<Value>>);

/// How one fitting of one brand stands.
enum Outcome {
    /// It was there already.
    There,
    /// It was missing and went in now.
    Added,
    /// It is not there, and why.
    Failed(String),
}

impl Outcome {
    fn of(result: Result<bool, String>) -> Self {
        match result {
            Ok(false) => Self::There,
            Ok(true) => Self::Added,
            Err(error) => Self::Failed(error),
        }
    }
    fn row(self, brand: &brand::Brand, fitting: Fitting) -> Value {
        let (state, note) = match self {
            Self::There => ("there", None),
            Self::Added => ("added", None),
            Self::Failed(error) => ("failed", Some(error)),
        };
        json!({"brand": brand.id, "name": brand.name, "fitting": fitting, "state": state, "note": note})
    }
}

/// Runs the check in the background and tells the Settings window when it
/// is done. The demo leaves the person's clients alone.
pub(crate) fn run(app: &tauri::AppHandle) {
    if app.state::<super::AppState>().demo {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = check(&app);
        *app.state::<LaunchCheck>()
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(result.clone());
        let _ = app.emit("agents:launch-check", result);
    });
}

fn check(app: &tauri::AppHandle) -> Value {
    let rows = agent_hud_runtime::brand_rows(&json!({})).unwrap_or(Value::Null);
    let here = |id: &str| {
        let row = rows
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| row["id"] == id);
        row.is_some_and(|row| row["here"] == true)
    };
    let service = app.try_state::<super::service::Service>();
    let on = |id: &str| {
        service.as_ref().is_none_or(|service| {
            let backend = service
                .backend
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            backend.runtime.agent_on(id)
        })
    };
    let hooks = service.as_ref().map(|service| {
        let hooks = service.hooks.lock().unwrap_or_else(PoisonError::into_inner);
        hooks.status(true)
    });
    let mut all = Vec::new();
    for brand in brand::ALL
        .iter()
        .filter(|brand| here(brand.id) && on(brand.id))
    {
        for fitting in agent_hud_runtime::brand_fittings(brand) {
            let outcome = match fitting {
                Fitting::Hooks | Fitting::Observer => hooks_outcome(hooks.as_ref(), brand.id),
                Fitting::Plugin => plugin(app, brand.id),
                Fitting::Tools => Outcome::of(super::mcp_clients::ensure(app, brand.id)),
            };
            all.push(outcome.row(brand, fitting));
        }
    }
    json!({"at": chrono::Utc::now().to_rfc3339(), "rows": all})
}

/// How a brand's hooks went in when the app started.
fn hooks_outcome(status: Option<&Value>, brand: &str) -> Outcome {
    let Some(status) = status else {
        return Outcome::Failed("Agent HUD's hooks are not running".into());
    };
    let mut rows = status["clients"].as_array().into_iter().flatten();
    let row = rows.find(|row| row["source"] == brand);
    match row {
        Some(row) if row["installed"] == true => Outcome::There,
        Some(row) => Outcome::Failed(
            row["notice"]
                .as_str()
                .or(status["notice"].as_str())
                .unwrap_or("The hooks are not in its settings")
                .to_owned(),
        ),
        None => Outcome::Failed(
            status["notice"]
                .as_str()
                .unwrap_or("The hooks are not in its settings")
                .to_owned(),
        ),
    }
}

fn plugin(app: &tauri::AppHandle, brand: &str) -> Outcome {
    match brand {
        "claude" => Outcome::of(super::claude_plugin::ensure(app)),
        "deepseek" => Outcome::of(super::deepseek_plugin::ensure(app)),
        _ => Outcome::Failed("Agent HUD has no plugin for this agent".into()),
    }
}

/// The last check's result (`status`), or a new check (`run`), for the
/// Settings window alone: null while the first check is still running.
#[tauri::command]
pub async fn native_launch_check(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    action: String,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("The launch check is shown in Settings".into());
    }
    match action.as_str() {
        "status" => {}
        "run" => {
            let again = app.clone();
            let result = tauri::async_runtime::spawn_blocking(move || check(&again))
                .await
                .map_err(|error| error.to_string())?;
            *app.state::<LaunchCheck>()
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(result);
        }
        _ => return Err("Unknown launch check action".into()),
    }
    let kept = app.state::<LaunchCheck>();
    let result = kept
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Ok(result.unwrap_or(Value::Null))
}
