//! Settings-only inventory. Inspection must never call the installing launch check.
use super::*;
use crate::{claude_plugin, deepseek_plugin, mcp_clients, service::Service};
use agent_hud_runtime::hooks;

fn plugin(app: &tauri::AppHandle, id: &str, change: Option<bool>) -> Result<Value, String> {
    let act = match id {
        "claude" => claude_plugin::act,
        "deepseek" => deepseek_plugin::act,
        _ => return Err("Unknown plugin".into()),
    };
    let status = act(app, "status")?;
    let present = status["installed"] == true || status["present"] == true;
    let disabled = status["enabled"] == false;
    let foreign = status["elsewhere"] == true;
    if let Some(enable) = change {
        if foreign {
            return Err("Plugin installed from a different folder".into());
        }
        if !enable && present {
            act(app, "remove")?;
        }
        if enable && !disabled {
            if id == "claude" {
                claude_plugin::ensure(app)?;
            } else {
                deepseek_plugin::ensure(app)?;
            }
        }
    }
    Ok(
        json!({"kind":"plugin","content":status["content"],"path":status["path"],"present":present,"disabled":disabled,"label":status["version"],"stale":status["fix"]=="update","error":foreign.then_some("Plugin installed from a different folder")}),
    )
}

fn items(
    app: &tauri::AppHandle,
    service: &Service,
    brand: &brand::Brand,
    change: Option<bool>,
) -> Vec<Value> {
    let id = brand.id;
    let mut items = vec![];
    let mut collect = |kind: &str, result: Result<Vec<Value>, String>| match result {
        Ok(rows) => items.extend(rows.into_iter().filter(|row| !row.is_null())),
        Err(e) => items.push(json!({"kind":kind,"error":e})),
    };
    let fittings = agent_hud_runtime::brand_fittings(brand);
    if let Some(extension) = service
        .extension
        .as_ref()
        .filter(|_| matches!(id, "claude" | "codex"))
    {
        collect(
            "remote",
            extension
                .agent_configuration(id, change.is_some())
                .map(|v| vec![v]),
        );
    }
    {
        let mut owner = service.hooks.lock().unwrap_or_else(PoisonError::into_inner);
        collect(
            "hooks",
            match change {
                Some(on) => owner.configure_agent(id, on).map(|_| vec![]),
                None => owner.configuration_items(id),
            },
        );
    }
    if fittings.contains(&Fitting::Tools) {
        collect("tools", mcp_clients::configuration(app, id, change));
    }
    if fittings.contains(&Fitting::Plugin) {
        collect("plugin", plugin(app, id, change).map(|v| vec![v]));
    }
    items
}

/// Check each physical profile once. A Build installation needs the
/// Cursor profile, even on a machine without the CLI or Cursor itself.
pub(super) fn profiles(rows: &Value) -> std::collections::BTreeMap<&str, String> {
    let mut profiles = std::collections::BTreeMap::new();
    for row in rows.as_array().into_iter().flatten() {
        let engines = row["engines"].as_array().into_iter().flatten();
        let shared = engines.clone().any(|e| e["source"] != row["id"]);
        for engine in engines.filter(|e| e["here"] == true) {
            let Some(source) = engine["source"].as_str() else {
                continue;
            };
            let name = if shared {
                &engine["name"]
            } else {
                &row["name"]
            };
            let name = name.as_str().unwrap_or(source);
            profiles
                .entry(source)
                .and_modify(|names: &mut String| *names = format!("{names} / {name}"))
                .or_insert_with(|| name.to_owned());
            if !shared {
                break;
            }
        }
    }
    profiles
}

pub(super) fn inventory(app: &tauri::AppHandle) -> Result<Vec<Value>, String> {
    crate::demo::leaves_clients_alone(app)?;
    let found = agent_hud_runtime::brand_rows(&json!({}))?;
    let names = profiles(&found);
    Ok(brand::ALL
        .iter()
        .map(|brand| json!({"id":brand.id,"name":names.get(brand.id).map_or(brand.name, String::as_str),"here":names.contains_key(brand.id)}))
        .collect())
}

pub(super) fn handle(
    app: &tauri::AppHandle,
    action: &str,
    target: Option<&str>,
) -> Result<Value, String> {
    crate::demo::leaves_clients_alone(app)?;
    let service = app
        .try_state::<Service>()
        .ok_or("Agent service unavailable")?;
    let brand = target.and_then(brand::by_id).ok_or("Unknown agent")?;
    let id = brand.id;
    if action == "inspect" {
        let data = service
            .hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .data_dir()
            .to_owned();
        let paused = hooks::paused(&data, id);
        let active = service
            .backend
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .runtime
            .agent_on(id);
        let items = items(app, &service, brand, None);
        return Ok(json!({"paused":paused,"active":active,"items":items}));
    }
    let enable = action == "repair";
    if enable
        && !inventory(app)?
            .iter()
            .any(|row| row["id"] == id && row["here"] == true)
    {
        return Err("Agent not found".into());
    }
    let _action = service
        .hook_actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    service
        .hooks
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pause_configuration(id, !enable)?;
    let results = items(app, &service, brand, Some(enable));
    let errors = results
        .iter()
        .filter_map(|r| r["error"].as_str())
        .collect::<Vec<_>>();
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(json!(hooks::setup_step(id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_and_cursor_use_one_profile_and_the_cli_its_own() {
        let cursor = brand::by_id("cursor").unwrap();
        let cli = brand::by_id("grok-cli").unwrap();
        let mut rows = json!([
            {"id":"cursor","name":"Cursor","engines":[{"source":"cursor","here":false}]},
            {"id":"grok-cli","engines":[
                {"name":"Grok Build","source":"cursor","here":true},
                {"name":"Grok CLI","source":"grok-cli","here":false}
            ]}
        ]);
        let build = profiles(&rows);
        assert_eq!(build.len(), 1);
        assert_eq!(build[cursor.id], "Grok Build");
        rows[0]["engines"][0]["here"] = true.into();
        rows[1]["engines"][1]["here"] = true.into();
        let all = profiles(&rows);
        assert_eq!(all.len(), 2);
        assert_eq!(all[cursor.id], "Cursor / Grok Build");
        assert_eq!(all[cli.id], "Grok CLI");
    }
}
