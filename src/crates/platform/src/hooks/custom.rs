//! Standard input from a registered third-party agent. Registry keys never
//! select a built-in adapter or contribute a path to the filesystem.
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};

fn valid_id(id: &str) -> bool {
    id.strip_prefix("custom-").is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 56
            && s.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            })
    })
}
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 80 && !name.chars().any(char::is_control)
}

fn registry(data: &Path) -> Result<BTreeMap<String, String>, String> {
    match fs::read(data.join("custom-agents.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("custom-agents.json: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e.to_string()),
    }
}

pub(super) fn registered(data: &Path, id: &str) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    registry(data).ok()?.remove(id).filter(|n| valid_name(n))
}

pub fn settings(data: &Path, params: &Value) -> Result<Value, String> {
    let mut agents = registry(data)?;
    if let Some(change) = params.get("change") {
        let id = change["id"]
            .as_str()
            .filter(|id| valid_id(id))
            .ok_or("Expected custom-<slug>")?;
        if change["remove"] == true {
            agents.remove(id);
        } else {
            let name = change["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| valid_name(s))
                .ok_or("Invalid agent name")?;
            agents.insert(id.into(), name.into());
        }
        crate::delivery::atomic_json(&data.join("custom-agents.json"), &agents)
            .map_err(|e| e.to_string())?;
    }
    Ok(json!(agents
        .into_iter()
        .filter(|(id, name)| valid_id(id) && valid_name(name))
        .map(|(id, name)| json!({"id":id,"name":name}))
        .collect::<Vec<_>>()))
}

pub(super) fn send(data: &Path, source: &str, payload: &Value, _output: &mut dyn std::io::Write) {
    let _ = super::transport::send(data, source, "hook", payload);
}

pub(super) fn receive(
    data: &Path,
    source: &str,
    payload: &Value,
    callbacks: &super::reminders::Reminders,
) -> bool {
    let Some(name) = registered(data, source) else {
        return false;
    };
    let Some(event) =
        agent_hud_core::StandardEvent::custom_report(source, &name, payload, super::now_ms())
    else {
        return false;
    };
    let mut reports = callbacks
        .reports
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if reports.len() >= 256 {
        return false;
    }
    reports.push(event);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_registrations_in_the_custom_namespace_are_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        for id in [
            "codex",
            "custom-",
            "custom-../agent",
            "custom--bad",
            "custom-A",
        ] {
            assert!(settings(data, &json!({"change":{"id":id,"name":"Demo"}})).is_err());
        }
        let id = "custom-team-2";
        assert!(registered(data, id).is_none());
        settings(data, &json!({"change":{"id":id,"name":"  Demo  "}})).unwrap();
        assert_eq!(registered(data, id).as_deref(), Some("Demo"));
        settings(data, &json!({"change":{"id":id,"remove":true}})).unwrap();
        assert!(registered(data, id).is_none());
        fs::write(data.join("custom-agents.json"), "broken").unwrap();
        assert!(settings(data, &json!({"change":{"id":id,"name":"Demo"}})).is_err());
        assert!(registered(data, id).is_none());
    }
}

#[cfg(all(test, unix))]
mod ipc {
    use super::*;
    use crate::hooks::{handle_with_io, reminders::Reminders, transport::Server};
    use agent_hud_core::requests::Requests;
    use std::sync::Arc;

    fn invoke(data: &Path, payload: Value) -> Vec<u8> {
        let mut out = Vec::new();
        let args = ["agent-hud", "hook", "custom-demo"].map(String::from);
        assert_eq!(
            handle_with_io(&args, data, &mut payload.to_string().as_bytes(), &mut out),
            Some(0)
        );
        out
    }

    #[test]
    fn only_live_registered_reports_reach_the_listener() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let reminders = Reminders::default();
        let _server = Server::start(
            &data,
            Requests::default(),
            Arc::new(|| {}),
            reminders.clone(),
        )
        .unwrap();
        let event = json!({"type":"session.created","session_id":"s"});
        assert!(invoke(&data, event.clone()).is_empty());
        settings(&data, &json!({"change":{"id":"custom-demo","name":"Demo"}})).unwrap();
        assert!(invoke(&data, event.clone()).is_empty());
        invoke(&data, json!({"type":"session.archived","session_id":"s"}));
        settings(&data, &json!({"change":{"id":"custom-demo","remove":true}})).unwrap();
        assert!(!receive(&data, "custom-demo", &event, &reminders));
        let reports = reminders.reports.lock().unwrap();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].session_id, "custom-demo:s");
    }
}
