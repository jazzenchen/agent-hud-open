//! Codex's models, as its app-server lists them, and the model a new thread
//! starts in.
use super::*;
use crate::delivery::models::{ModelParameter, ModelParameters, ParameterOption, RequestedModel};
use serde_json::{json, Value};

/// How many pages of `model/list` are read at most.
const PAGES: usize = 5;

const TIER: &str = "serviceTier";

// Codex lists extra tiers per model. "default" explicitly requests standard
// speed, whereas omitting serviceTier inherits the thread or client setting.
fn speeds(row: &Value, configured: Option<&str>) -> Option<ModelParameters> {
    let mut options = vec![ParameterOption {
        value: "default".into(),
        name: "Standard".into(),
        increases_model_cost: false,
    }];
    for tier in row["serviceTiers"].as_array()? {
        let Some(value) = models::text(&tier["id"]) else {
            continue;
        };
        if options.iter().any(|option| option.value == value) {
            continue;
        }
        options.push(ParameterOption {
            name: models::text(&tier["name"]).unwrap_or_else(|| value.clone()),
            value,
            increases_model_cost: false,
        });
    }
    if options.len() == 1 {
        return None;
    }
    let default = configured
        .into_iter()
        .chain(row["defaultServiceTier"].as_str())
        .find(|id| options.iter().any(|option| option.value == *id))
        .unwrap_or("default");
    Some(ModelParameters {
        fields: vec![ModelParameter {
            id: TIER.into(),
            name: "Speed".into(),
            default: default.into(),
            options,
        }],
        combinations: Vec::new(),
    })
}

fn speed(model: Option<&RequestedModel>) -> Option<&str> {
    model?.parameters()?.get(TIER).map(String::as_str)
}

// An app-server can accept a thread but drop a tier the account no longer
// has. Do not submit a turn in a different tier from the one chosen.
pub(in crate::delivery) fn confirm_speed(
    model: Option<&RequestedModel>,
    reply: &Value,
) -> Result<()> {
    if let Some(tier) = speed(model) {
        if reply[TIER] != tier {
            return Err(Failure::Rejected(format!(
                "Codex did not confirm service tier {tier}"
            )));
        }
    }
    Ok(())
}

/// What `thread/start` asks for: the folder, and the model when one is named.
/// `thread/start` for `request` in `folder`. In a Codex Desktop project the
/// thread joins it and gets all its roots as its workspace, as a thread the
/// person opens there does, so it may write in the project's other roots
/// too, not only in its own folder (#246).
pub(crate) fn thread_start(
    folder: &Path,
    request: &StartRequest,
    project: Option<&super::Project>,
) -> Value {
    let mut params = json!({"cwd":folder,"ephemeral":false});
    if let Some(project) = project {
        params["projectId"] = json!(project.id());
        params["runtimeWorkspaceRoots"] = json!(project.roots().collect::<Vec<_>>());
    }
    thread_options(
        &mut params,
        request.model.as_ref(),
        request.reasoning_effort.as_deref(),
        request.permission.as_deref(),
    );
    params
}

pub(super) fn thread_options(
    params: &mut Value,
    model: Option<&RequestedModel>,
    effort: Option<&str>,
    permission: Option<&str>,
) {
    if let Some(model) = model {
        params["model"] = json!(&**model);
    }
    if let Some(tier) = speed(model) {
        params[TIER] = json!(tier);
    }
    if let Some(effort) = effort {
        params["config"] = json!({"model_reasoning_effort":effort});
    }
    if let Some((approval, sandbox)) = preset(permission) {
        params["approvalPolicy"] = json!(approval);
        params["sandbox"] = json!(sandbox);
    }
}

/// The approval policy and sandbox of one of Codex's presets, by the id
/// `SessionStarts::permission_levels` gives it.
fn preset(level: Option<&str>) -> Option<(&'static str, &'static str)> {
    match level? {
        "read-only" => Some(("on-request", "read-only")),
        "auto" => Some(("on-request", "workspace-write")),
        "full-access" => Some(("never", "danger-full-access")),
        _ => None,
    }
}

/// The reasoning effort `thread/start` resolved from Codex's effective config
/// (`config.toml` and any project layers).
pub(crate) fn started_effort(started: &Value) -> Option<String> {
    started["reasoningEffort"]
        .as_str()
        .map(str::trim)
        .filter(|effort| !effort.is_empty())
        .map(str::to_owned)
}

/// Materializes a newly started thread with its title and persists any
/// configured reasoning effort (`thread/settings/update`) so a later
/// `thread/resume` draining `thread/queue/add` does not fall back to `null`
/// (Open #153). Persisting the effort is best-effort: any failure (including
/// older builds rejecting the method, timeouts, or a broken pipe) is logged
/// and ignored so the already-created thread still queues its first message.
pub(crate) fn persist_started_thread(
    id: &str,
    title: &str,
    started: &Value,
    mut mutate: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    mutate("thread/name/set", json!({"threadId": id, "name": title}))?;
    if let Some(effort) = started_effort(started) {
        if let Err(error) = mutate(
            "thread/settings/update",
            json!({"threadId": id, "effort": effort}),
        ) {
            eprintln!("Codex thread/settings/update for {id} skipped: {error}");
        }
    }
    Ok(())
}

/// The models Codex offers, from a short-lived app-server. Its own choice is
/// the model its settings name, else the one it marks as its default.
pub(crate) fn models(config: &StartConfig) -> Result<models::Models> {
    let route = config
        .codex_queue()
        .ok_or_else(|| Failure::Unavailable("Codex executable".into()))?;
    let mut server = process::StdioServer::open(
        &route.program()?,
        &config.codex_data,
        &route.environment,
        Duration::from_secs(20),
    )?;
    let settings = server.request("config/read", json!({})).ok();
    let result = catalog(&mut server, settings.as_ref());
    server.end();
    result
}

pub(super) fn catalog(
    server: &mut process::StdioServer,
    settings: Option<&Value>,
) -> Result<models::Models> {
    let mut pages = Vec::new();
    let mut cursor = Value::Null;
    for _ in 0..PAGES {
        let page = server.request("model/list", json!({"cursor":cursor}))?;
        cursor = page["nextCursor"].clone();
        pages.push(page);
        if !cursor.is_string() {
            break;
        }
    }
    Ok(listed(settings, &pages))
}

fn listed(settings: Option<&Value>, pages: &[Value]) -> models::Models {
    let configured = settings.and_then(|value| value["config"]["service_tier"].as_str());
    let rows = pages
        .iter()
        .flat_map(|page| page["data"].as_array().cloned().unwrap_or_default())
        .collect::<Vec<_>>();
    let models: Vec<models::Model> = rows
        .iter()
        .filter_map(|row| {
            let id = models::text(&row["id"]).or_else(|| models::text(&row["model"]))?;
            let efforts = row["supportedReasoningEfforts"]
                .as_array()
                .map(|values| {
                    values
                        .iter()
                        .filter_map(|value| {
                            let effort = models::text(&value["reasoningEffort"])?;
                            Some(models::ReasoningEffort {
                                name: effort.clone(),
                                id: effort,
                                description: models::text(&value["description"]),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|values| !values.is_empty());
            Some(models::Model {
                name: models::text(&row["displayName"]).unwrap_or_else(|| id.clone()),
                id,
                quota: None,
                supported_reasoning_efforts: efforts,
                parameters: speeds(row, configured),
                default_reasoning_effort: models::text(&row["defaultReasoningEffort"]),
            })
        })
        .collect();
    let default = settings
        .and_then(|value| models::text(&value["config"]["model"]))
        .or_else(|| {
            rows.iter()
                .find(|row| row["isDefault"] == true)
                .and_then(|row| models::text(&row["id"]))
        });
    let default_reasoning_effort = settings
        .and_then(|value| models::text(&value["config"]["model_reasoning_effort"]))
        .or_else(|| {
            default.as_deref().and_then(|default| {
                models
                    .iter()
                    .find(|row| row.id == default)
                    .and_then(|row| row.default_reasoning_effort.clone())
            })
        });
    models::Models {
        provider: Provider::Codex,
        default,
        default_reasoning_effort,
        models,
        aliases: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_settings_name_the_default_before_codexs_own() {
        let page = json!({"data":[
            {"id":"gpt-6.1-sol","displayName":"GPT-6.1-Sol","isDefault":true,
             "supportedReasoningEfforts":[{"reasoningEffort":"low","description":"Fast"},
                                           {"reasoningEffort":"high","description":"Deep"}],
             "defaultReasoningEffort":"low"},
            {"id":"gpt-6-luna","displayName":"GPT-6-Luna","isDefault":false}
        ],"nextCursor":null});
        let list = listed(None, std::slice::from_ref(&page));
        assert_eq!(list.default.as_deref(), Some("gpt-6.1-sol"));
        assert_eq!(list.default_reasoning_effort.as_deref(), Some("low"));
        assert_eq!(list.models.len(), 2);
        assert_eq!(list.models[1].name, "GPT-6-Luna");
        assert_eq!(
            list.models[0].supported_reasoning_efforts.as_ref().unwrap()[1].id,
            "high"
        );
        assert_eq!(
            list.models[0].supported_reasoning_efforts.as_ref().unwrap()[1]
                .description
                .as_deref(),
            Some("Deep")
        );
        let chosen = json!({"config":{"model":"gpt-6-luna","model_reasoning_effort":"high"}});
        let chosen_list = listed(Some(&chosen), &[page]);
        assert_eq!(chosen_list.default.as_deref(), Some("gpt-6-luna"));
        assert_eq!(
            chosen_list.default_reasoning_effort.as_deref(),
            Some("high")
        );
    }

    #[test]
    fn speed_follows_the_model_catalog_and_the_current_client_preference() {
        let page = json!({"data":[
            {"id":"sol","serviceTiers":[{"id":"priority","name":"Fast"},{"id":"ultrafast","name":"Ultrafast"}]},
            {"id":"astra","serviceTiers":[{"id":"priority","name":"Fast"}],"defaultServiceTier":"priority"},
            {"id":"regular","serviceTiers":[]}
        ]});
        let settings = json!({"config":{"service_tier":"ultrafast"}});
        let list = listed(Some(&settings), &[page]);
        let sol = &list.models[0].parameters.as_ref().unwrap().fields[0];
        assert_eq!(sol.id, "serviceTier");
        assert_eq!(sol.default, "ultrafast");
        assert_eq!(
            sol.options
                .iter()
                .map(|o| o.name.as_str())
                .collect::<Vec<_>>(),
            ["Standard", "Fast", "Ultrafast"]
        );
        let astra = &list.models[1].parameters.as_ref().unwrap().fields[0];
        assert_eq!(astra.default, "priority");
        assert_eq!(astra.options.len(), 2);
        assert!(list.models[2].parameters.is_none());
        for tier in ["default", "priority", "ultrafast"] {
            let model: RequestedModel =
                serde_json::from_value(json!({"id":"sol", "parameters":{"serviceTier":tier}}))
                    .unwrap();
            let values = model.parameters().unwrap();
            assert!(list.check_parameters("sol", values).is_ok());
            assert_eq!(
                list.check_parameters("astra", values).is_ok(),
                tier != "ultrafast"
            );
            let mut params = json!({});
            thread_options(&mut params, Some(&model), Some("high"), None);
            assert_eq!(
                params,
                json!({"model":"sol","serviceTier":tier,"config":{"model_reasoning_effort":"high"}})
            );
            confirm_speed(Some(&model), &json!({"serviceTier":tier})).unwrap();
            assert!(confirm_speed(Some(&model), &json!({"serviceTier":null})).is_err());
        }
        let unsupported = [("fast".into(), "true".into())].into();
        assert!(list.check_parameters("sol", &unsupported).is_err());
    }

    #[test]
    fn a_new_thread_names_its_model_only_when_asked() {
        let mut request = StartRequest {
            images: Vec::new(),
            provider: Provider::Codex,
            request_id: "r".into(),
            text: "hi".into(),
            folder: String::new(),
            title: None,
            model: None,
            reasoning_effort: None,
            app: None,
            permission: None,
        };
        assert!(thread_start(&std::env::temp_dir(), &request, None)
            .get("model")
            .is_none());
        request.model = Some("gpt-6-luna".into());
        assert!(thread_start(&std::env::temp_dir(), &request, None)
            .get("serviceTier")
            .is_none());
        assert_eq!(
            thread_start(&std::env::temp_dir(), &request, None)["model"],
            "gpt-6-luna"
        );
    }

    /// A thread started in a Codex Desktop project gets every root of it as
    /// its workspace, as one the person opens there does (#246).
    #[test]
    fn a_thread_in_a_project_gets_all_its_roots() {
        let base = std::env::temp_dir();
        let (own, shared) = (base.join("workspace/worker"), base.join("parent"));
        let project = super::super::Project {
            id: "p1".into(),
            roots: vec![(own.clone(), own.clone()), (shared.clone(), shared.clone())],
        };
        let request = StartRequest {
            images: Vec::new(),
            provider: Provider::Codex,
            request_id: "r".into(),
            text: "hi".into(),
            folder: own.display().to_string(),
            title: None,
            model: None,
            reasoning_effort: None,
            app: None,
            permission: None,
        };
        let params = thread_start(&own, &request, Some(&project));
        assert_eq!(params["projectId"], "p1");
        assert_eq!(params["runtimeWorkspaceRoots"], json!([own, shared]));
        let alone = thread_start(&own, &request, None);
        assert!(alone.get("runtimeWorkspaceRoots").is_none());
        assert!(alone.get("projectId").is_none());
    }

    #[test]
    fn a_started_thread_persists_its_configured_effort_after_materializing() {
        let mut calls = Vec::new();
        persist_started_thread(
            "t1",
            "Check build",
            &json!({"thread":{"id":"t1"},"model":"gpt-6.2-sol","reasoningEffort":"ultra"}),
            |method, params| {
                calls.push((method.to_owned(), params));
                Ok(json!({}))
            },
        )
        .unwrap();
        assert_eq!(
            calls,
            vec![
                (
                    "thread/name/set".into(),
                    json!({"threadId":"t1","name":"Check build"})
                ),
                (
                    "thread/settings/update".into(),
                    json!({"threadId":"t1","effort":"ultra"})
                ),
            ]
        );
    }

    #[test]
    fn a_started_thread_without_configured_effort_skips_settings_update() {
        let mut calls = Vec::new();
        persist_started_thread(
            "t2",
            "Default effort",
            &json!({"thread":{"id":"t2"},"model":"gpt-6.2-sol","reasoningEffort":null}),
            |method, params| {
                calls.push((method.to_owned(), params));
                Ok(json!({}))
            },
        )
        .unwrap();
        assert_eq!(
            calls,
            vec![(
                "thread/name/set".into(),
                json!({"threadId":"t2","name":"Default effort"})
            )]
        );
    }

    #[test]
    fn settings_update_errors_are_best_effort_and_do_not_abort_start() {
        for failure in [
            Failure::Rejected("unknown variant".into()),
            Failure::TimedOut,
            Failure::AcceptanceUncertain,
            Failure::Io("broken pipe".into()),
        ] {
            persist_started_thread(
                "t3",
                "Best effort",
                &json!({"reasoningEffort":"high"}),
                |method, _| {
                    if method == "thread/settings/update" {
                        Err(failure.clone())
                    } else {
                        Ok(json!({}))
                    }
                },
            )
            .unwrap();
        }
        let err = persist_started_thread(
            "t4",
            "Materialize failure still aborts",
            &json!({"reasoningEffort":"high"}),
            |method, _| {
                if method == "thread/name/set" {
                    Err(Failure::AcceptanceUncertain)
                } else {
                    Ok(json!({}))
                }
            },
        )
        .unwrap_err();
        assert_eq!(err, Failure::AcceptanceUncertain);
    }
}
