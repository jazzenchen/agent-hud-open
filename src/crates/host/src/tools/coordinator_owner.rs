//! Owner-approved external coordinator grants, available only in native Settings.
use super::coordinator_grant::Grant;
use serde_json::{json, Value};
use std::sync::{Mutex, PoisonError};
use tauri::Manager;

#[derive(Default)]
pub(crate) struct CoordinatorGrants(pub(super) Mutex<Option<Grant>>);

/// Owner-only, native Settings request; never exposed on the tools channel.
pub(crate) fn coordinator_owner(
    app: &tauri::AppHandle,
    snapshot: &Value,
    params: &Value,
) -> Result<Value, String> {
    let grants = app.state::<CoordinatorGrants>();
    let mut grant = grants.0.lock().unwrap_or_else(PoisonError::into_inner);
    match params["action"].as_str() {
        Some("revoke") => {
            *grant = None;
            Ok(json!({"revoked":true}))
        }
        Some("issue") => {
            if snapshot["settings"]["agentMessages"] != true {
                return Err("Enable agent messaging first".into());
            }
            let targets = params["targets"].as_array().ok_or("Choose sessions")?;
            let mut chosen = Vec::new();
            for target in targets {
                let id = target["id"].as_str().ok_or("Session ID required")?;
                let source = target["source"].as_str().ok_or("Session source required")?;
                let found = snapshot["sessions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|s| {
                        s["id"] == id
                            && s["source"] == source
                            && s["parentId"].is_null()
                            && s["archived"] != true
                    });
                if !found {
                    return Err("Choose a live main session".into());
                }
                chosen.push((source.to_owned(), id.to_owned()));
            }
            let issued = Grant::issue(
                params["name"].as_str().unwrap_or_default(),
                chosen,
                std::time::Instant::now(),
            )?;
            let answer =
                json!({"token":issued.token(),"id":issued.session_id(),"expiresInSeconds":1800});
            *grant = Some(issued);
            Ok(answer)
        }
        _ => Err("Unknown coordinator settings action".into()),
    }
}
