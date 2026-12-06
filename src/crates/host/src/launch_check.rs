//! The check at launch: for every brand with an engine on this computer,
//! whether what Agent HUD puts into it (its hooks, its plugin, its observer,
//! the HUD tools: the brand's fittings) is there, adding what is missing, and
//! one result the person is shown in Settings. Nothing here is a setting:
//! all of it goes in by default (owner, 2026-12-05), into the brands that
//! are on.
//!
//! Each fitting stands one of: there; added now; ours but older than this
//! copy, left as it is (a client that stops running changed hooks until the
//! person reviews them, Codex); turned off by the person in the client; or
//! failed. The last three carry the one fix a button runs (`fix`): install,
//! update or turn on. Nothing the person turned off is turned on without
//! that button (owner, 2026-12-06).
//!
//! The hooks go in when the app starts (`Runtime::delegate_hook_owner`);
//! this reads how that went. A plugin and the HUD tools go in here, through
//! the same owners the Settings buttons use.
use agent_hud_runtime::brand::model::{self as brand, Fitting};
use agent_hud_runtime::l10n::tr;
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
    /// It was missing or older and went in now.
    Added,
    /// Ours but older than this copy, left as it is until the person asks.
    Older(String),
    /// The person turned it off in the client.
    Off(String),
    /// It is not there, and why.
    Failed(String),
    /// In place, but sessions running now cannot use it, and why: nothing
    /// here fixes that.
    Cut(String),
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
        let (state, note, fix) = match self {
            Self::There => ("there", None, None),
            Self::Added => ("added", None, None),
            Self::Older(note) => ("older", Some(note), Some("update")),
            Self::Off(note) => ("off", Some(note), Some("enable")),
            Self::Failed(error) => ("failed", Some(error), Some("install")),
            Self::Cut(note) => ("cut", Some(note), None),
        };
        // What running sessions need to take it, once it went in or changed.
        let after = (!matches!(state, "there" | "cut")).then(|| after(brand.id, fitting));
        json!({"brand": brand.id, "name": brand.name, "fitting": fitting,
            "state": state, "note": note, "fix": fix, "after": after})
    }
}

/// What the person does for running sessions to take a fitting that went in
/// or changed.
fn after(brand: &str, fitting: Fitting) -> String {
    match (brand, fitting) {
        ("claude", Fitting::Plugin) => {
            tr!("Claude Code sessions already running use it once you run /reload-plugins in them, or start them again.")
        }
        ("deepseek", Fitting::Plugin) => tr!("Restart DeepSeek Harness to load it."),
        (brand, Fitting::Hooks) if agent_hud_runtime::hooks::asks_again(brand) => {
            agent_hud_runtime::hooks::setup_step(brand).unwrap_or_default()
        }
        _ => tr!("Sessions already running take it after they restart."),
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
        keep(&app, result);
    });
}

fn keep(app: &tauri::AppHandle, result: Value) {
    *app.state::<LaunchCheck>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(result.clone());
    let _ = app.emit("agents:launch-check", result);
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
                Fitting::Hooks | Fitting::Observer => hooks_outcome(hooks.as_ref(), brand),
                Fitting::Plugin => plugin(app, brand.id),
                Fitting::Tools => tools(app, brand),
            };
            all.push(outcome.row(brand, fitting));
        }
    }
    let brands = summary(&all);
    json!({"at": chrono::Utc::now().to_rfc3339(), "rows": all, "brands": brands})
}

/// For each brand with something off, the one row its page shows, with the
/// one button: turned off first, then older, then failed; last a note
/// that running sessions cannot use one, which has no button.
fn summary(rows: &[Value]) -> Vec<Value> {
    let mut brands: Vec<Value> = Vec::new();
    let rank = |state: &Value| match state.as_str() {
        Some("off") => 0,
        Some("older") => 1,
        Some("failed") => 2,
        Some("cut") => 3,
        _ => 4,
    };
    for row in rows.iter().filter(|row| rank(&row["state"]) < 4) {
        match brands.iter_mut().find(|kept| kept["brand"] == row["brand"]) {
            Some(kept) if rank(&row["state"]) < rank(&kept["state"]) => *kept = row.clone(),
            Some(_) => {}
            None => brands.push(row.clone()),
        }
    }
    brands
}

/// How a brand's hooks went in when the app started.
fn hooks_outcome(status: Option<&Value>, brand: &brand::Brand) -> Outcome {
    let Some(status) = status else {
        return Outcome::Failed(tr!("Agent HUD's hooks are not running"));
    };
    let mut rows = status["clients"].as_array().into_iter().flatten();
    let row = rows.find(|row| row["source"] == brand.id);
    let notice = |row: Option<&Value>| {
        row.and_then(|row| row["notice"].as_str())
            .or(status["notice"].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| tr!("The hooks are not in its settings"))
    };
    match row {
        Some(row) if row["installed"] == true => Outcome::There,
        // Left as they are: updating them has the client ask for a review.
        Some(row)
            if row["state"] == "older" && agent_hud_runtime::hooks::asks_again(brand.id) =>
        {
            Outcome::Older(tr!(
                "Agent HUD's hooks in {{name}} are from an older version. Updating them makes {{name}} ask you to review them again before it runs them.",
                name = brand.name
            ))
        }
        row => Outcome::Failed(notice(row)),
    }
}

fn plugin(app: &tauri::AppHandle, brand: &str) -> Outcome {
    match brand {
        "claude" => {
            if super::claude_plugin::standing(app).1 {
                return Outcome::Off(tr!("Claude Code has Agent HUD's plugin turned off, so messages to Claude Code sessions do not arrive. Turn it on in Claude Code's plugins."));
            }
            let outcome = Outcome::of(super::claude_plugin::ensure(app));
            match (&outcome, super::claude_plugin::standing(app).0.as_deref()) {
                (Outcome::Failed(_), _) => outcome,
                (_, Some("update")) => Outcome::Older(tr!(
                    "Claude Code runs an older Agent HUD plugin than this version's."
                )),
                _ => outcome,
            }
        }
        "deepseek" => Outcome::of(super::deepseek_plugin::ensure(app)),
        _ => Outcome::Failed(tr!("Agent HUD has no plugin for this agent")),
    }
}

/// The HUD tools: one the person turned off in the client stays off.
fn tools(app: &tauri::AppHandle, brand: &brand::Brand) -> Outcome {
    if super::mcp_clients::turned_off(app, brand.id) {
        return Outcome::Off(tr!(
            "The HUD tools are turned off in {{name}}. Agent HUD leaves them off until you turn them on.",
            name = brand.name
        ));
    }
    let outcome = Outcome::of(super::mcp_clients::ensure(app, brand.id));
    if brand.id == "codex"
        && matches!(outcome, Outcome::There)
        && agent_hud_runtime::hud_tools::codex_tools_cut()
    {
        return Outcome::Cut(tr!("Agent HUD was updated while Codex was open, so Codex sessions open since then can't send messages until Codex starts its tools again: start a new Codex session, or restart Codex."));
    }
    outcome
}

/// Runs the fix a row offers (`fix`) for one fitting of one brand, as the
/// person asked with its button.
fn fix(app: &tauri::AppHandle, brand: &str, fitting: Fitting, fix: &str) -> Result<(), String> {
    match (fitting, fix) {
        (Fitting::Plugin, _) if brand == "claude" => {
            super::claude_plugin::act(app, fix).map(|_| ())
        }
        (Fitting::Plugin, _) if brand == "deepseek" => {
            super::deepseek_plugin::ensure(app).map(|_| ())
        }
        (Fitting::Tools, "enable") => super::mcp_clients::turn_on(app, brand),
        (Fitting::Tools, _) => super::mcp_clients::ensure(app, brand).map(|_| ()),
        (Fitting::Hooks | Fitting::Observer, _) => {
            let service = app
                .try_state::<super::service::Service>()
                .ok_or_else(|| tr!("Agent HUD's hooks are not running"))?;
            let mut hooks = service.hooks.lock().unwrap_or_else(PoisonError::into_inner);
            if fitting == Fitting::Hooks {
                hooks.update_client(brand)
            } else {
                hooks.set_enabled(true)
            }
        }
        _ => Err("Unknown fix".into()),
    }
}

/// The last check's result (`status`), a new check (`run`), or one row's
/// fix and then a new check (`fix`, naming `brand`, `fitting` and the
/// row's `fix`), for the Settings window alone: null while the first check
/// is still running. A fix answers the check with what running sessions need
/// to take it (`after`).
#[tauri::command]
pub async fn native_launch_check(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    action: String,
    brand: Option<String>,
    fitting: Option<Fitting>,
    fix: Option<String>,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("The launch check is shown in Settings".into());
    }
    let mut after_fix = None;
    match action.as_str() {
        "status" => {}
        "run" | "fix" => {
            let again = app.clone();
            let result = tauri::async_runtime::spawn_blocking(move || {
                if action == "fix" {
                    let brand = brand.ok_or("A fix names its brand")?;
                    let fitting = fitting.ok_or("A fix names its fitting")?;
                    let what = fix.ok_or("A fix names what it does")?;
                    self::fix(&again, &brand, fitting, &what)?;
                    return Ok::<_, String>((check(&again), Some(after(&brand, fitting))));
                }
                Ok((check(&again), None))
            })
            .await
            .map_err(|error| error.to_string())??;
            after_fix = result.1;
            keep(&app, result.0);
        }
        _ => return Err("Unknown launch check action".into()),
    }
    let kept = app.state::<LaunchCheck>();
    let result = kept
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let mut result = result.unwrap_or(Value::Null);
    if let (Some(after), Some(result)) = (after_fix, result.as_object_mut()) {
        result.insert("after".into(), json!(after));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brand_shows_its_one_row_off_first_then_older_then_failed() {
        let row = |brand: &str, state: &str| json!({"brand": brand, "state": state});
        let rows = [
            row("codex", "there"),
            row("codex", "failed"),
            row("codex", "older"),
            row("claude", "added"),
            row("claude", "off"),
            row("kimi", "there"),
        ];
        let brands = summary(&rows);
        assert_eq!(brands.len(), 2);
        assert_eq!(brands[0]["state"], "older");
        assert_eq!(brands[1]["state"], "off");
    }
}
