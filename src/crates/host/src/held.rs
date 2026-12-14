//! The HUD's bubble of messages that wait for the person
//! (`agent_hud_messaging::held`), as one command with a method: `state`, or
//! `act` with a message's `id` and an `action`. Both answer what waits now,
//! which every HUD window also hears as `hud:held` when it changes. It runs
//! off the UI thread: a send may take a while.
use crate::{messages::AgentMessages, service::Service};
use agent_hud_runtime::delivery::SessionTarget;
use serde_json::{json, Value};
use std::sync::{Arc, PoisonError};
use tauri::Manager;

#[tauri::command]
pub(crate) async fn held_request(
    app: tauri::AppHandle,
    method: String,
    params: Value,
) -> Result<Value, String> {
    let answered = tauri::async_runtime::spawn_blocking(move || answer(&app, &method, &params))
        .await
        .map_err(|_| "The message bubble's work stopped".to_owned())
        .and_then(|answer| answer);
    // The bubble tells the person only that it didn't work; why is kept here.
    if let Err(error) = &answered {
        eprintln!("Agent HUD message bubble: {error}");
    }
    answered
}

fn answer(app: &tauri::AppHandle, method: &str, params: &Value) -> Result<Value, String> {
    let messages = messages(app)?;
    match method {
        "state" => messages.held(None, &|_| false),
        "act" => {
            let id = params["id"].as_str().unwrap_or_default();
            let action = params["action"].as_str().unwrap_or_default();
            messages.held(Some((id, action)), &|session| take(app, session))
        }
        _ => Err("Unknown message bubble request".into()),
    }
}

/// Takes a held message's session over, through the one entry to that.
fn take(app: &tauri::AppHandle, session: &SessionTarget) -> bool {
    let service = app.state::<Service>();
    let actions = service
        .backend
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .actions
        .clone();
    let asked = json!({"sessions":[{"source":session.provider.as_str(),"id":session.session_id}]});
    let came = actions.and_then(|actions| actions.act("take", &asked).ok());
    came.is_some_and(|came| came["sessions"][0]["came"] == "done")
}

/// Agent messages, once the app's data is there.
pub(crate) fn messages(app: &tauri::AppHandle) -> Result<Arc<AgentMessages>, String> {
    let service = app.state::<Service>();
    let backend = service
        .backend
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    backend
        .messages
        .clone()
        .ok_or_else(|| "Application data is loading".into())
}
