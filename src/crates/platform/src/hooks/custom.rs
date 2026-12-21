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

fn registered(data: &Path, id: &str) -> Option<String> {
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
