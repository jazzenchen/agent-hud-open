//! Grok CLI's local model catalog and the project holding an existing session.
use super::{
    models::{self, Model, Models, ReasoningEffort},
    Failure, Provider, Result, StartConfig,
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub(super) fn home(config: &StartConfig) -> PathBuf {
    let env = super::starts::client_environment(config);
    crate::hud_tools::Places::new(&config.home, &env).grok_home()
}

#[cfg(target_os = "macos")]
#[path = "grok/macos.rs"]
pub(super) mod build;
#[cfg(not(target_os = "macos"))]
#[path = "grok/unsupported.rs"]
pub(super) mod build;

fn read(file: &Path) -> Option<String> {
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return None;
    }
    fs::read_to_string(file).ok()
}

pub(super) fn models(config: &StartConfig) -> Result<Models> {
    let root = home(config);
    let cache = read(&root.join("models_cache.json"))
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or_default();
    let config = read(&root.join("config.toml"))
        .and_then(|text| text.parse::<toml_edit::DocumentMut>().ok())
        .unwrap_or_default();
    let prefs = |key: &str| config.get("models")?.get(key);
    let setting = |key: &str| prefs(key)?.as_str().map(str::to_owned);
    let mut list = std::collections::BTreeMap::new();
    for (id, row) in cache["models"].as_object().into_iter().flatten() {
        let info = &row["info"];
        if !models::valid_model_id(id) || !info.is_object() || info["hidden"] == true {
            continue;
        }
        let efforts: Vec<_> = info["reasoning_efforts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|level| {
                let id = level["value"].as_str().or_else(|| level["id"].as_str())?;
                Some(ReasoningEffort {
                    id: id.into(),
                    name: level["label"].as_str().unwrap_or(id).into(),
                    description: level["description"].as_str().map(str::to_owned),
                })
            })
            .collect();
        list.insert(
            id.clone(),
            Model {
                id: id.clone(),
                name: info["name"].as_str().unwrap_or(id).into(),
                quota: None,
                parameters: None,
                default_reasoning_effort: info["reasoning_effort"].as_str().map(str::to_owned),
                supported_reasoning_efforts: (!efforts.is_empty()).then_some(efforts),
            },
        );
    }
    // Only picker ids and labels leave this reader. A [model.*] table may
    // also contain credentials, or only override a built-in model's key.
    if let Some(custom) = config.get("model").and_then(|v| v.as_table_like()) {
        for (id, row) in custom.iter().filter(|(id, _)| models::valid_model_id(id)) {
            let model = list.entry(id.to_owned()).or_insert_with(|| Model {
                id: id.into(),
                name: id.into(),
                quota: None,
                supported_reasoning_efforts: None,
                parameters: None,
                default_reasoning_effort: None,
            });
            if let Some(name) = row.get("name").and_then(|name| name.as_str()) {
                model.name = name.into();
            }
        }
    }
    for key in ["hidden_models", "disabled_models"] {
        if let Some(excluded) = prefs(key).and_then(|v| v.as_array()) {
            for id in excluded.iter().filter_map(|v| v.as_str()) {
                list.remove(id);
            }
        }
    }
    if list.is_empty() {
        return Err(Failure::Unavailable(
            "Grok CLI has no local model catalog yet".into(),
        ));
    }
    Ok(Models {
        provider: Provider::Grok,
        default: setting("default").filter(|id| list.contains_key(id)),
        default_reasoning_effort: setting("default_reasoning_effort"),
        models: list.into_values().collect(),
        aliases: false,
    })
}

/// The TUI registry identifies a terminal for display and hook delivery.
/// It is not a lock. ACP can resume the same local id while a TUI is open.
pub(super) fn terminals(config: &StartConfig) -> BTreeMap<String, u32> {
    let rows = read(&home(config).join("active_sessions.json"))
        .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
        .unwrap_or_default();
    rows.into_iter()
        .filter_map(|row| {
            let id = row["session_id"].as_str()?;
            let pid = i32::try_from(row["pid"].as_i64()?).ok()?;
            let start = row["pid_start"].as_i64().map(|us| us / 1_000_000);
            (pid > 1 && crate::os::process_runs(pid, start)).then(|| (id.to_owned(), pid as u32))
        })
        .collect()
}

pub(super) fn history(config: &StartConfig, id: &str) -> Option<PathBuf> {
    agent_hud_agents::grok::history::folder(&home(config), id)
}
