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

pub(super) fn handle(
    app: &tauri::AppHandle,
    action: &str,
    target: Option<&str>,
) -> Result<Value, String> {
    crate::demo::leaves_clients_alone(app)?;
    let service = app
        .try_state::<Service>()
        .ok_or("Agent service unavailable")?;
    let data = service
        .hooks
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .data_dir()
        .to_owned();
    let found = agent_hud_runtime::brand_rows(&json!({}))?;
    let here = |id: &str| {
        found
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| r["id"] == id && r["here"] == true)
    };
    if action == "inspect" {
        let mut rows = vec![];
        for brand in brand::ALL {
            let id = brand.id;
            let paused = hooks::paused(&data, id);
            let here = here(id);
            let active = service
                .backend
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .runtime
                .agent_on(id);
            let items = items(app, &service, brand, None);
            if paused || (!items.is_empty() && here) || items.iter().any(|i| i["present"] == true) {
                rows.push(
                    json!({"id":id,"name":brand.name,"paused":paused,"active":active,"here":here,"items":items}),
                );
            }
        }
        return Ok(json!(rows));
    }
    let brand = target.and_then(brand::by_id).ok_or("Unknown agent")?;
    let id = brand.id;
    let enable = action == "repair";
    if enable && !here(id) {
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
