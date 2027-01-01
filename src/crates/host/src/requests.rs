//! The Settings, Statistics and HUD pages' requests: the runtime's methods,
//! the phone share's and the product's, and the display preferences'.
use crate::{
    coordinator, presentation,
    service::{wake_collector, Service, DATA},
    system, AppState,
};
use agent_hud_runtime::CachedOpen;
use serde_json::Value;
use std::sync::{atomic::Ordering, Arc, PoisonError};
use tauri::Manager;

#[tauri::command]
pub(crate) async fn native_request(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    method: String,
    params: Value,
    service: tauri::State<'_, Service>,
) -> Result<Value, String> {
    // What the person agrees to, they agree to in Settings alone.
    let in_settings = window.label() == "main";
    let backend = Arc::clone(&service.backend);
    let latest_snapshot = Arc::clone(&service.latest_snapshot);
    let hooks = Arc::clone(&service.hooks);
    let custom_bridge = Arc::clone(&service.custom_bridge);
    let local_agents = Arc::clone(&service.local_agents);
    let hook_actions = Arc::clone(&service.hook_actions);
    let stopped = Arc::clone(&service.stopped);
    let extension = service.extension.clone();
    let share = service.share.clone();
    let collection = Arc::clone(&service.collection);
    let wake = Arc::clone(&service.wake);
    tauri::async_runtime::spawn_blocking(move || {
        if method == "coordinator_owner" {
            if !in_settings || app.state::<AppState>().demo {
                return Err("Coordinator grants require local Settings".into());
            }
            let snapshot = latest_snapshot.read().unwrap_or_else(PoisonError::into_inner)
                .clone().ok_or("No snapshot")?;
            return crate::tools::coordinator_owner(&app, &snapshot, &params);
        }
        if method == "gemini_chat" {
            if !in_settings || app.state::<AppState>().demo {
                return Err("Gemini Chat requires local Settings".into());
            }
            let snapshot = latest_snapshot.read().unwrap_or_else(PoisonError::into_inner)
                .clone().ok_or("No snapshot")?;
            return agent_hud_runtime::gemini_chat(&snapshot, &params);
        }
        if method == "custom_bridge" {
            let status_payload = |data: &std::path::Path| {
                serde_json::json!({
                    "bridges": custom_bridge.bridges(),
                    "localAgents": local_agents.statuses(&custom_bridge),
                    "allowedExtensionIds": crate::custom_bridge_host::user_extension_ids(data),
                    "officialExtensionIds": crate::custom_bridge_host::OFFICIAL_EXTENSION_IDS,
                    "quotas": custom_bridge.quotas(),
                })
            };
            let action = params["action"].as_str().unwrap_or("status");
            if matches!(action, "status" | "refresh") {
                if action == "refresh" && !app.state::<AppState>().demo {
                    local_agents.reconcile();
                }
                let data = hooks
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .data_dir()
                    .to_path_buf();
                return Ok(status_payload(&data));
            }
            if matches!(action, "allow_extension_id" | "remove_extension_id") {
                if !in_settings {
                    return Err("Extension IDs are managed in Settings".into());
                }
                crate::demo::leaves_clients_alone(&app)?;
                let extension_id = params["extensionId"]
                    .as_str()
                    .or_else(|| params["extension_id"].as_str())
                    .ok_or("extensionId is required")?;
                let data = hooks
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .data_dir()
                    .to_path_buf();
                if action == "allow_extension_id" {
                    crate::custom_bridge_host::allow_extension_id(&data, extension_id)?;
                } else {
                    crate::custom_bridge_host::remove_extension_id(&data, extension_id)?;
                }
                return Ok(status_payload(&data));
            }
            if matches!(action, "add_local_agent" | "remove_local_agent") {
                if !in_settings {
                    return Err("Local agents are managed in Settings".into());
                }
                crate::demo::leaves_clients_alone(&app)?;
                let data = hooks
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .data_dir()
                    .to_path_buf();
                if action == "add_local_agent" {
                    let directory = params["directory"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .ok_or("directory is required")?;
                    let name = params["name"].as_str();
                    let icon = params["icon"].as_str();
                    let id = local_agents.add_local_agent(
                        std::path::Path::new(directory),
                        name,
                        icon,
                    )?;
                    custom_bridge.notify_registration_changed(Some(&id));
                } else {
                    let agent_id = params["agentId"]
                        .as_str()
                        .or_else(|| params["agent_id"].as_str())
                        .ok_or("agentId is required")?;
                    local_agents.remove_local_agent(agent_id)?;
                    custom_bridge.notify_registration_changed(Some(agent_id));
                }
                wake_collector(&wake, DATA);
                return Ok(status_payload(&data));
            }
            let raw_session = params["session_id"].as_str();
            let (agent_id, native_session_id) = if let Some(id) = params["agent_id"].as_str() {
                (
                    id.to_owned(),
                    raw_session.map(|s| {
                        s.strip_prefix(&format!("{id}:"))
                            .unwrap_or(s)
                            .to_owned()
                    }),
                )
            } else if let Some((id, native)) =
                raw_session.and_then(crate::messages::split_custom_session)
            {
                (id.to_owned(), Some(native.to_owned()))
            } else {
                return Err("agent_id or custom session_id is required".into());
            };
            let attachments = crate::messages::parse_attachment_paths(&params)
                .and_then(|p| agent_hud_runtime::hooks::custom_bridge::load_attachments(&p))?;
            let require_reply = params["require_reply"].as_bool().unwrap_or(false);
            let timeout_ms = params["timeout_ms"].as_u64().or_else(|| {
                require_reply
                    .then_some(agent_hud_runtime::hooks::custom_bridge::REPLY_TIMEOUT_MS)
            });
            let wait = if require_reply {
                agent_hud_runtime::hooks::custom_bridge::REPLY_COMMAND_TIMEOUT
            } else {
                agent_hud_runtime::hooks::custom_bridge::DEFAULT_COMMAND_TIMEOUT
            };
            let result = custom_bridge.send_command(
                &agent_id,
                agent_hud_runtime::hooks::custom_bridge::BridgeCommand {
                    action: action.to_owned(),
                    session_id: native_session_id,
                    text: params["text"].as_str().map(str::to_owned),
                    title: params["title"].as_str().map(str::to_owned),
                    require_reply,
                    timeout_ms,
                    attachments,
                },
                wait,
            )?;
            return serde_json::to_value(result).map_err(|e| e.to_string());
        }
        // A session the HUD shows opens from the published snapshot, never
        // behind a collection pass. When its client could not open it, only
        // its log takes the lock: the client is not asked a second time.
        if method == "open_session" {
            if let Some((agent_id, native_id)) = params["id"]
                .as_str()
                .and_then(crate::messages::split_custom_session)
            {
                if custom_bridge
                    .agent_info(agent_id)
                    .is_some_and(|info| info.capabilities.focus)
                {
                    let res = custom_bridge.send_command(
                        agent_id,
                        agent_hud_runtime::hooks::custom_bridge::BridgeCommand {
                            action: "focus".into(),
                            session_id: Some(native_id.to_owned()),
                            ..Default::default()
                        },
                        agent_hud_runtime::hooks::custom_bridge::DEFAULT_COMMAND_TIMEOUT,
                    )?;
                    return Ok(serde_json::json!({"opened": res.ok, "error": res.error}));
                }
            }
            let snapshot = latest_snapshot
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let (Some(id), Some(snapshot)) = (params["id"].as_str(), snapshot) {
                let demo = app.state::<AppState>().demo;
                match agent_hud_runtime::open_cached_session(&snapshot, id, demo) {
                    CachedOpen::Done(result) => return result,
                    CachedOpen::Reveal => {
                        let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
                        return backend.runtime.reveal_session(id);
                    }
                    CachedOpen::Unlisted => {}
                }
            }
        }
        // Answered by the share's own thread, never under the Backend lock
        // its usage reads take.
        if method == "phone_share" {
            return share
                .as_ref()
                .ok_or("Sharing with phones is not part of this app")?
                .request(
                    params["method"].as_str().ok_or("Phone sharing method is required")?,
                    params.get("params").cloned().unwrap_or(Value::Null),
                );
        }
        if method == "extension" {
            return extension
                .as_deref()
                .ok_or("No product extension is installed")?
                .request(
                    params["method"].as_str().ok_or("Extension method is required")?,
                    params.get("params").cloned().unwrap_or(Value::Null),
                );
        }
        if method == "custom_agents" {
            if !in_settings {
                return Err("Custom agents are managed in Settings".into());
            }
            crate::demo::leaves_clients_alone(&app)?;
            if let Some(pick) = params["pick"].as_str() {
                return system::pick_agent_path(&app, pick);
            }
            let result = {
                let hooks = hooks.lock().unwrap_or_else(PoisonError::into_inner);
                hooks.custom_agents(&params)
            };
            if result.is_ok() && params.get("change").is_some() {
                local_agents.reconcile();
                custom_bridge.notify_registration_changed(params["change"]["id"].as_str());
                wake_collector(&wake, DATA);
            }
            return result;
        }
        if method == "standard_plugins" {
            if !in_settings {
                return Err("Plugins are managed in Settings".into());
            }
            crate::demo::leaves_clients_alone(&app)?;
            let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
            return backend.runtime.standard_plugin_settings(&params);
        }
        // Waiting for Desktop to open must never hold the snapshot lock.
        if method == "open_shared_codex" {
            if !in_settings {
                return Err("Open Codex Desktop from Settings".into());
            }
            crate::demo::leaves_clients_alone(&app)?;
            crate::cli::launch_shared_desktop()?;
            return Ok(Value::Null);
        }
        if method == "set_agent_switch" {
            if !in_settings {
                return Err("An agent's switch is turned in Settings".into());
            }
            let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
            return backend.set_agent_switch(&app, &params);
        }
        if method == "set_agent_engine" {
            if !in_settings {
                return Err("An agent's engine is chosen in Settings".into());
            }
            let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
            return backend.set_agent_engine(&app, &params);
        }
        // What the person does with sessions. Their agents are asked after
        // the lists changed, and never with the Backend lock held.
        if method == "session_action" {
            let actions = backend
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .actions
                .clone()
                .ok_or("Application data is loading")?;
            let action = params["action"].as_str().unwrap_or_default();
            return actions.act(action, &params);
        }
        if method == "brand_rows" {
            if !in_settings {
                return Err("Where a client is installed is shown and set in Settings".into());
            }
            // With how each agent's ACP server stands, which only the
            // senders in this app know; none where Agent HUD drives none.
            let mut rows = agent_hud_runtime::brand_rows(&params)?;
            if let Ok(messages) = crate::held::messages(&app) {
                for row in rows.as_array_mut().into_iter().flatten() {
                    let id = row["id"].as_str().unwrap_or_default().to_owned();
                    if let Some(status) = messages.acp_status(&id) {
                        row["acp"] = serde_json::json!(status);
                    }
                }
            }
            return Ok(rows);
        }
        // Where a client's program is names the person's folders, and the
        // path they write for one is run: both belong to Settings on this
        // computer. Any other window gets the plain answer below.
        if matches!(method.as_str(), "client_installs" | "set_program_path") {
            if !in_settings {
                return Err("Where a client is installed is shown and set in Settings".into());
            }
            if method == "client_installs" {
                return agent_hud_runtime::client_installs(&params);
            }
            let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
            return backend.set_program_path(&app, &params);
        }
        // The picture behind the app's windows is kept as a file beside
        // settings; only the Settings window may replace or take it away.
        if matches!(method.as_str(), "set_background_image" | "clear_background_image")
            && !in_settings
        {
            return Err("The background picture is chosen in Settings".into());
        }
        let mut params=params;
        // The demo never reaches outside its own folder: no login item, no
        // client's hooks.
        if method=="set_setting" && app.state::<AppState>().demo && matches!(params["key"].as_str(),Some("launchAtLogin"|"clientHooks"|"optInApprovals")) {
            return Err(agent_hud_runtime::l10n::tr("The demo leaves this setting alone."));
        }
        if method=="set_setting" {if let Some(value)=app.state::<system::System>().set_setting(params["key"].as_str().ok_or("Setting key is required")?,&params["value"])? {params["value"]=value;}}
        if method=="set_setting" && params["key"]=="clientHooks" {
            let enabled=params["value"].as_bool().ok_or("clientHooks must be a boolean")?;
            let _action=hook_actions.lock().unwrap_or_else(PoisonError::into_inner);
            if stopped.load(Ordering::Acquire){return Err("The application is stopping".into());}
            // The transport owns waiting connections and may join on stop. It
            // must be configured before taking the serial collector's lock.
            let previous={
                let mut hooks=hooks.lock().unwrap_or_else(PoisonError::into_inner);
                let previous=hooks.is_listening();hooks.set_enabled(enabled)?;previous
            };
            let result=backend.lock().unwrap_or_else(PoisonError::into_inner).request(&app,&method,params);
            if result.is_err(){
                let mut hooks=hooks.lock().unwrap_or_else(PoisonError::into_inner);
                if hooks.set_enabled(previous).is_err(){return Err("The hook setting failed and its previous listener state could not be restored".into());}
            }
            return result;
        }
        // A changed client's opt-in approval hook goes in or comes out as
        // client hooks do: before the setting is saved, and back when it is not.
        if method=="set_setting" && params["key"]=="optInApprovals" {
            let sources:Vec<String>=serde_json::from_value(params["value"].clone()).map_err(|_|"optInApprovals must be a list of client ids")?;
            let _action=hook_actions.lock().unwrap_or_else(PoisonError::into_inner);
            if stopped.load(Ordering::Acquire){return Err("The application is stopping".into());}
            let previous={
                let mut hooks=hooks.lock().unwrap_or_else(PoisonError::into_inner);
                let previous=hooks.opted_in();hooks.set_opted_in(sources)?;previous
            };
            let result=backend.lock().unwrap_or_else(PoisonError::into_inner).request(&app,&method,params);
            if result.is_err() && hooks.lock().unwrap_or_else(PoisonError::into_inner).set_opted_in(previous).is_err(){
                return Err("The approval setting failed and its previous hooks could not be restored".into());
            }
            return result;
        }
        let _turn = agent_hud_runtime::Runtime::collection_turn(&collection, &method, &params);
        let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
        // Success and failure notifications share this serial application owner.
        let edited=if method=="set_setting"{params["key"].as_str().map(str::to_owned)}else{None};
        let result=backend.request(&app,&method,params);
        // A newly enabled client's logs are read by the next collection pass.
        if result.is_ok() && method=="set_provider" {wake_collector(&wake, DATA);}
        if result.is_ok(){if let Some(key)=edited{if let Some(view)=app.state::<presentation::Presentation>().manual_app_edit(&key){coordinator::presentation_changed(&app,&view);}}}
        result
    })
    .await
    .map_err(|error| format!("Native worker failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn presentation_request(
    app: tauri::AppHandle,
    method: String,
    params: Value,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let owner=app.state::<presentation::Presentation>();
        let value=match method.as_str(){
            "state"=>return Ok(owner.view()),"import"=>owner.import(params)?,"update"=>owner.update(params)?,"source_update"=>{let value=owner.source_update(params)?;app.state::<Service>().request_pass();value},"layout"=>owner.set_layout(params)?,
            "save"=>{
                let service=app.state::<Service>();
                // Lock order is Backend then Presentation, as it is for all local tools.
                let mut backend=service.backend.lock().unwrap_or_else(PoisonError::into_inner);
                let previous=backend.snapshot.as_ref().map(|v|v["settings"].clone()).unwrap_or(Value::Null);
                let mut committed=Value::Null;
                let result=owner.save_panel_with(params["screen"].as_str().unwrap_or("all"),|patch|{
                    if patch.as_object().is_some_and(|v|!v.is_empty()){backend.runtime.set_presentation_values(patch)?;committed=patch.clone();}Ok(())
                });
                if result.is_err()&&committed.is_object(){let rollback=serde_json::Value::Object(committed.as_object().unwrap().keys().map(|key|(key.clone(),previous[key].clone())).collect());backend.runtime.set_presentation_values(&rollback).map_err(|error|format!("Display save failed and app settings could not be restored: {error}"))?;}
                if committed.is_object(){service.request_pass();}
                result?
            },
            "discard"=>owner.discard_panel(params["screen"].as_str().unwrap_or("all")),
            "release"=>owner.release_hold(params["screen"].as_str().unwrap_or("all")),
            _=>return Err("Unknown display preference operation".into()),
        };
        coordinator::presentation_changed(&app,&value);Ok(value)
    }).await.map_err(|e|e.to_string())?
}
