use super::*;
use crate::acp::fake::{Fake, Offers};
use crate::delivery::{acp::AcpDriver, fixtures::StartFixture, By, Provider, StartApp};
use std::{fs, os::unix::net::UnixListener};

#[test]
fn grok_build_requires_a_turn_ack_and_keeps_the_created_id_on_failure() {
    let fixture = StartFixture::new();
    let request = StartRequest {
        provider: Provider::Grok,
        app: Some(StartApp::Desktop),
        title: Some("First line\nMore text".into()),
        ..fixture.request()
    };
    let folder = fixture.home().join("project");
    for (ack, state) in [
        (
            Ok(json!({"turnId": uuid::Uuid::new_v4().to_string()})),
            "started",
        ),
        (Ok(json!({})), "uncertain"),
        (Err(Failure::Rejected("declined".into())), "rejected"),
    ] {
        let mut methods = Vec::new();
        let mut id = String::new();
        let receipt = create(&folder, &request, |method, body| {
            methods.push(method.to_owned());
            match method {
                "CreateSession" => {
                    id = body["sessionId"].as_str().unwrap().to_owned();
                    assert!(valid_uuid(&id));
                    assert_eq!(body["local"], json!({}));
                    assert_eq!(body["sessionOptions"]["workspacePaths"], json!([folder]));
                    Ok(json!({}))
                }
                "SetSessionTitle" => {
                    assert_eq!(body["sessionId"], id);
                    assert_eq!(body["title"], "First line");
                    Err(Failure::Rejected("title unavailable".into()))
                }
                "SendMessage" => {
                    assert_eq!(body["sessionId"], id);
                    assert_eq!(body["messageId"], request.request_id);
                    assert_eq!(body["text"], request.text);
                    assert!(body.get("requestedModel").is_none());
                    assert_eq!(body["turnOptions"]["hostFiresTurnHooks"], true);
                    ack.clone()
                }
                _ => panic!("unexpected call {method}"),
            }
        })
        .unwrap();
        assert_eq!(methods, ["CreateSession", "SetSessionTitle", "SendMessage"]);
        assert_eq!(receipt.provider, Provider::Cursor);
        assert_eq!(receipt.channel, Some(Means::AgentHost));
        assert_eq!(receipt.session_id, Some(format!("cursor:{id}")));
        assert_eq!(
            receipt.turn_id.as_deref(),
            ack.as_ref().ok().and_then(|a| a["turnId"].as_str())
        );
        assert_eq!(receipt.state, state);
        assert_eq!(receipt.reason.is_none(), state == "started");
    }
    let rejected = create(&folder, &request, |method, _| {
        assert_eq!(method, "CreateSession");
        Err(Failure::Rejected("cannot create".into()))
    });
    assert!(matches!(rejected, Err(Failure::Rejected(_))));
}

#[test]
fn grok_build_resolves_the_selected_desktop_variant_before_creating_a_session() {
    let fixture = StartFixture::new();
    let folder = fixture.home().join("project");
    let request = StartRequest {
        provider: Provider::Grok,
        app: Some(StartApp::Desktop),
        model: Some("Grok 4.7".into()),
        reasoning_effort: Some("Low".into()),
        ..fixture.request()
    };
    for key in ["effort", "reasoning", "reasoning_effort"] {
        let offered = json!({"defaultModelId":"default","models":[
            {"modelId":"default","displayName":"Auto"},
            {"modelId":"grok-4.7","displayName":"Grok 4.7","parameters":[
                {"id":"fast","options":[{"value":"true"}]},
                {"id":key,"options":[{"value":"low","displayName":"Low"},{"value":"high","displayName":"High"}]}],
                "variants":[{"isDefaultNonMax":true,"parameters":[{"id":key,"value":"high"}]}]}
        ]});
        let listed = catalog::list(&offered, &Value::Null).unwrap();
        assert_eq!(listed.default.as_deref(), Some("default"));
        assert!(listed.models[0].supported_reasoning_efforts.is_none());
        assert_eq!(
            listed.models[1].default_reasoning_effort.as_deref(),
            Some("high")
        );
        let resolved = json!({"modelId":"grok-4.7","parameters":[
            {"id":"context","value":"256k"},{"id":key,"value":"low"},{"id":"fast","value":"true"}]});
        let mut sent = 0;
        let result = create(&folder, &request, |method, body| match method {
            "ListModels" => Ok(offered.clone()),
            "ResolveModel" => {
                assert_eq!(
                    body,
                    json!({"modelId":"grok-4.7","changedParameters":[{"id":key,"value":"low"}]})
                );
                Ok(json!({"requestedModel":resolved}))
            }
            "CreateSession" | "SetSessionTitle" => Ok(json!({})),
            "SendMessage" => {
                sent += 1;
                assert_eq!(body["requestedModel"], resolved);
                Ok(json!({"turnId":uuid::Uuid::new_v4().to_string()}))
            }
            _ => panic!("unexpected method {method}"),
        })
        .unwrap();
        assert_eq!(result.state, "started");
        assert_eq!(sent, 1);

        let declined = create(&folder, &request, |method, _| match method {
            "ListModels" => Ok(offered.clone()),
            "ResolveModel" => Ok(
                json!({"requestedModel":{"modelId":"grok-4.7","parameters":[{"id":key,"value":"high"}]}}),
            ),
            _ => panic!("created a chat with the wrong effort"),
        });
        assert!(matches!(declined, Err(Failure::Rejected(_))));
        let cli_only = StartRequest {
            model: Some("grok-4.7-build-fast".into()),
            ..request.clone()
        };
        assert!(matches!(
            create(&folder, &cli_only, |method, _| {
                assert_eq!(method, "ListModels");
                Ok(offered.clone())
            }),
            Err(Failure::InvalidInput(_))
        ));
    }
}

#[test]
fn grok_build_offers_follow_the_local_host_and_do_not_leak_cli_settings() {
    let fixture = StartFixture::new();
    let provider = Provider::Grok;
    let config = fixture.config();
    let path = socket(&config);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let rows = [
        json!({"id":"cursor:test","source":"cursor","clientId":"grok-build","cwd":fixture.home().join("project")}),
    ];
    let mut starts = fixture.starts();
    assert!(!starts
        .update_offers(&rows)
        .iter()
        .any(|o| o.provider == provider));
    let listener = UnixListener::bind(&path).unwrap();
    let request = StartRequest {
        provider,
        app: Some(StartApp::Desktop),
        ..fixture.request()
    };
    assert_eq!(request.session_provider(), Provider::Cursor);
    let offer = starts
        .update_offers(&rows)
        .into_iter()
        .find(|o| o.provider == provider)
        .unwrap();
    assert_eq!(offer.app, "desktop");
    assert_eq!(offer.folders, ["~/project"]);
    assert!(offer.apps.is_empty() && offer.permissions.is_empty());
    let acp = AcpDriver::with_helper(
        Default::default(),
        Fake::new(Offers::default()).launcher(),
        config,
        fixture.root.join("bin/grok"),
    );
    let mut both = starts.with_acp(Some(acp));
    let offer = both
        .update_offers(&rows)
        .into_iter()
        .find(|o| o.provider == provider)
        .unwrap();
    assert_eq!(offer.apps, ["cli", "desktop"]);
    assert!(both.model_at_start_in(provider, true));
    assert!(both.effort_at_start_in(provider, true));
    // An unavailable ListModels on the host must not expose CLI ids on Desktop.
    let host = std::thread::spawn(move || drop(listener.accept()));
    let choices = both.choices(Some(&offer), provider, false).unwrap();
    host.join().unwrap();
    assert!(choices.models.is_empty());
    assert!(choices.managed_start);
    assert!(!choices.apps[0].permissions.is_empty());
    assert!(choices.apps[1].permissions.is_empty());
    assert!(!choices.apps[1].model_at_start && !choices.apps[1].reasoning_effort_at_start);
    fs::remove_file(path).unwrap();
    assert!(matches!(
        both.start_as(request, &[offer], By::Here),
        Err(Failure::Unsupported(_))
    ));
    assert!(both.start_apps(provider).is_empty());
}

fn variant(context: &str, effort: &str, fast: &str) -> Value {
    json!({"modelId":"grok-4.7","maxMode":context=="500k","parameters":[
        {"id":"context","value":context},{"id":"reasoning_effort","value":effort},{"id":"fast","value":fast}
    ]})
}

fn build_models() -> Value {
    let mut base = variant("256k", "high", "true");
    base["isDefaultNonMax"] = json!(true);
    json!({"defaultModelId":"default","models":[
        {"modelId":"default","displayName":"Auto"},
        {"modelId":"grok-4.7","parameters":[
            {"id":"context","options":[{"value":"256k","displayName":"256K"},{"value":"500k","displayName":"500K","increasesModelCost":true}]},
            {"id":"reasoning_effort","options":[{"value":"low"},{"value":"high"}]},
            {"id":"fast","options":[{"value":"true"},{"value":"false"}]}
        ],"variants":[base,variant("500k","low","false"),variant("500k","high","false")]}
    ]})
}

fn followup() -> crate::delivery::SendRequest {
    serde_json::from_value(json!({"provider":"cursor","sessionId":format!("cursor:{}",crate::delivery::fixtures::SESSION),
        "requestId":crate::delivery::fixtures::REQUEST,"text":"Continue"})).unwrap()
}

#[test]
fn grok_build_lists_the_session_variant_and_constrained_options() {
    let reply = build_models();
    let saved = variant("500k", "low", "false");
    let catalog = catalog::list(&reply, &saved).unwrap();
    assert_eq!(catalog.default.as_deref(), Some("grok-4.7"));
    assert_eq!(catalog.default_reasoning_effort.as_deref(), Some("low"));
    let params = catalog.models[1].parameters.as_ref().unwrap();
    assert_eq!(params.fields.len(), 2);
    assert_eq!(params.fields[0].default, "500k");
    assert_eq!(params.fields[0].options[1].name, "500K");
    assert!(params.fields[0].options[1].increases_model_cost);
    assert_eq!(params.fields[1].default, "false");
    assert_eq!(params.combinations.len(), 3);
    assert_eq!(
        json!(params.combinations[1]),
        json!({"context":"500k","reasoningEffort":"low","fast":"false"})
    );
    assert!(catalog.models[0].parameters.is_none());
}

#[test]
fn grok_build_applies_native_options_before_first_send_and_refuses_silent_substitutions() {
    let fixture = StartFixture::new();
    let folder = fixture.home().join("project");
    let mut request = StartRequest {
        provider: Provider::Grok,
        app: Some(StartApp::Desktop),
        reasoning_effort: Some("low".into()),
        ..fixture.request()
    };
    let model = json!({"id":"grok-4.7","parameters":{"fast":"false","context":"500k"}});
    request.model = Some(serde_json::from_value(model.clone()).unwrap());
    assert_eq!(json!(request.model), model);
    let resolved = variant("500k", "low", "false");
    let receipt = create(&folder, &request, |method, body| match method {
        "ListModels" => Ok(build_models()),
        "ResolveModel" => {
            assert_eq!(
                body["changedParameters"],
                json!([
                    {"id":"context","value":"500k"},
                    {"id":"fast","value":"false"},
                    {"id":"reasoning_effort","value":"low"}
                ])
            );
            Ok(json!({"requestedModel":resolved}))
        }
        "CreateSession" | "SetSessionTitle" => Ok(json!({})),
        "SendMessage" => {
            assert_eq!(body["requestedModel"], resolved);
            Ok(json!({"turnId":uuid::Uuid::new_v4().to_string()}))
        }
        _ => panic!("unexpected call {method}"),
    })
    .unwrap();
    assert_eq!(receipt.state, "started");
    let declined = create(&folder, &request, |method, _| match method {
        "ListModels" => Ok(build_models()),
        "ResolveModel" => Ok(json!({"requestedModel":variant("256k","low","false")})),
        _ => panic!("unexpected call after context substitution: {method}"),
    });
    assert!(matches!(declined, Err(Failure::Rejected(_))));
    request.model = Some(
        serde_json::from_value(json!({"id":"grok-4.7","parameters":{"context":"1m"}})).unwrap(),
    );
    let invalid = create(&folder, &request, |method, _| {
        assert_eq!(method, "ListModels");
        Ok(build_models())
    });
    assert!(matches!(invalid, Err(Failure::InvalidInput(_))));
}

#[test]
fn grok_build_follows_the_current_host_selection_even_after_an_external_edit() {
    let request = followup();
    let id = native_id(&request.session_id).unwrap();
    for current in [
        variant("500k", "low", "false"),
        variant("256k", "high", "true"),
        Value::Null,
    ] {
        let turn = uuid::Uuid::new_v4().to_string();
        let mut calls = Vec::new();
        let result = follow_up(id, &request, |method, body| {
            calls.push(method.to_owned());
            assert_eq!(body["sessionId"], id);
            match method {
                "ListSessions" => {
                    Ok(json!({"sessions":[{"sessionId":id,"requestedModel":current}]}))
                }
                "SendMessage" => {
                    if current.is_null() {
                        assert!(body.get("requestedModel").is_none())
                    } else {
                        assert_eq!(body["requestedModel"], current)
                    }
                    Ok(json!({"turnId":turn}))
                }
                _ => panic!("unexpected call {method}"),
            }
        })
        .unwrap();
        assert_eq!(result, turn);
        assert_eq!(calls, ["ListSessions", "SendMessage"]);
    }
}

#[test]
fn grok_build_changes_effort_in_place_and_can_return_to_auto() {
    let mut request = followup();
    let id = native_id(&request.session_id).unwrap();
    for auto in [false, true] {
        request.model = auto.then(|| "default".into());
        request.reasoning_effort = (!auto).then(|| "high".into());
        let resolved = if auto {
            json!({"modelId":"default"})
        } else {
            variant("500k", "high", "false")
        };
        let current = variant("500k", "low", "false");
        follow_up(id, &request, |method, body| match method {
            "ListSessions" => Ok(json!({"sessions":[{"sessionId":id,"requestedModel":current}]})),
            "ListModels" => Ok(build_models()),
            "ResolveModel" => {
                if auto {
                    assert_eq!(body, json!({"modelId":"default"}));
                } else {
                    assert_eq!(
                        body["changedParameters"],
                        json!([
                            {"id":"context","value":"500k"},
                            {"id":"fast","value":"false"},
                            {"id":"reasoning_effort","value":"high"}
                        ])
                    );
                }
                Ok(json!({"requestedModel":resolved}))
            }
            "SendMessage" => {
                assert_eq!(body["sessionId"], id);
                assert_eq!(body["requestedModel"], resolved);
                Ok(json!({"turnId":uuid::Uuid::new_v4().to_string()}))
            }
            _ => panic!("unexpected call {method}"),
        })
        .unwrap();
    }
}
