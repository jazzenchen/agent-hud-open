use super::*;

fn ask(method: &str, id: Value) -> Value {
    json!({"id":id,"method":method,"params":{"threadId":"thread","turnId":"turn","itemId":"item","command":"pwd","permissions":{"network":{"enabled":true}}}})
}

#[test]
fn answers_are_bound_to_the_request_and_never_grant_the_session() {
    let requests = Requests::default();
    let mut cards = Approvals::new(requests.clone(), "thread", "turn");
    let command = ask(COMMAND, json!(7));
    assert!(cards.receive(&command));
    assert!(cards.receive(&command));
    assert!(cards.receive(&ask(PERMISSIONS, json!("7"))));
    let views = requests.views(0);
    assert_eq!(views.len(), 2);
    for view in views {
        let id = view["id"].as_str().unwrap();
        assert!(requests.answer(id, &json!({"kind":"always"}), 0).is_err());
        requests.answer(id, &json!({"kind":"allow"}), 0).unwrap();
    }
    assert_eq!(
        cards.ready().unwrap().rpc,
        json!({"id":7,"result":{"decision":"accept"}})
    );
    assert_eq!(
        cards.ready().unwrap().rpc,
        json!({"id":"7","result":{"permissions":{"network":{"enabled":true}},"scope":"turn"}})
    );
    assert!(cards.ready().is_none());
}

#[test]
fn resolution_disconnect_and_expiry_close_the_card() {
    let requests = Requests::default();
    let mut cards = Approvals::new(requests.clone(), "thread", "turn");
    let mut rpc = ask(FILE, json!(1));
    rpc["params"]["turnId"] = json!("old");
    assert!(!cards.receive(&rpc));
    assert!(cards.receive(&ask(FILE, json!(2))));
    cards.receive(
        &json!({"method":"serverRequest/resolved","params":{"threadId":"thread","requestId":2}}),
    );
    assert!(requests.views(0).is_empty());
    assert!(cards.ready().is_none());
    assert!(cards.receive(&ask(FILE, json!(3))));
    requests.expire(crate::hooks::now_ms() + 86_400_000);
    assert_eq!(
        cards.ready().unwrap().rpc,
        json!({"id":3,"result":{"decision":"decline"}})
    );
    assert!(cards.receive(&ask(COMMAND, json!(4))));
    drop(cards);
    assert!(requests.views(0).is_empty());
}

#[test]
fn questions_use_answer_keys_and_secrets_are_not_forwarded() {
    let requests = Requests::default();
    let mut cards = Approvals::new(requests.clone(), "thread", "turn");
    let mut rpc = ask(QUESTION, json!(5));
    rpc["params"]["questions"] =
        json!([{"id":"q","header":"Pick","question":"Which?","isSecret":true}]);
    assert!(!cards.receive(&rpc));
    rpc["params"]["questions"][0]["isSecret"] = json!(false);
    assert!(cards.receive(&rpc));
    let view = &requests.views(0)[0];
    requests
        .answer(
            view["id"].as_str().unwrap(),
            &json!({"kind":"answer","answers":{"q":{"custom":"here"}}}),
            0,
        )
        .unwrap();
    assert_eq!(
        cards.ready().unwrap().rpc["result"],
        json!({"answers":{"q":{"answers":["here"]}}})
    );
}

#[test]
fn a_command_with_only_cancel_as_the_negative_choice_still_gets_a_card() {
    let mut rpc = ask(COMMAND, json!(9));
    rpc["params"]["availableDecisions"] =
        json!(["accept",{"acceptWithExecpolicyAmendment":{}},"cancel"]);
    assert!(card(&rpc, 0).is_some());
    assert_eq!(
        response(&rpc, &json!({"kind":"deny"})),
        json!({"decision":"cancel"})
    );
    assert_eq!(response(&rpc, &Value::Null), json!({"decision":"cancel"}));
}

#[test]
fn a_patch_card_shows_only_paths_from_the_matching_turn() {
    let requests = Requests::default();
    let mut cards = Approvals::new(requests.clone(), "thread", "turn");
    let mut event = json!({"method":"item/fileChange/patchUpdated","params":{"threadId":"thread","turnId":"turn","itemId":"item","changes":[{"path":"a.rs","diff":"private"}]}});
    assert!(cards.receive(&event));
    event["params"]["turnId"] = json!("old");
    event["params"]["changes"][0]["path"] = json!("other");
    assert!(!cards.receive(&event));
    assert!(cards.receive(&ask(FILE, json!(5))));
    assert_eq!(requests.views(0)[0]["detail"], "a.rs");
}

#[test]
fn only_explicit_nonblocking_questions_can_run_and_skip_uses_the_original_rpc() {
    let requests = Requests::default();
    let mut cards = Approvals::new(requests.clone(), "thread", "turn");
    let mut rpc = ask(QUESTION, json!("question-1"));
    rpc["params"]["questions"] = json!([
        {"id":"first","question":"Same?","options":[{"label":"Yes","description":"Apply"}],"isOther":false},
        {"id":"second","question":"Same?","options":null},
        {"id":"skip","question":"Why?"}
    ]);
    assert_eq!(card(&rpc, 0).unwrap()["isBlocking"], true);
    rpc["params"]["isBlocking"] = json!(false);
    assert!(cards.receive(&rpc));
    assert_eq!(
        requests.attention("codex", "thread")[0]["isBlocking"],
        false
    );
    let view = &requests.views(0)[0];
    assert_eq!(view["allowsSkip"], true);
    let key = view["id"].as_str().unwrap();
    assert!(requests
        .answer(
            key,
            &json!({"kind":"answer","answers":{"first":{"custom":"other"}}}),
            0
        )
        .is_err());
    requests.answer(key, &json!({"kind":"answer","answers":{"first":{"selected":["Yes"]},"second":{"custom":"Later"}}}), 0).unwrap();
    assert_eq!(
        cards.ready().unwrap().rpc,
        json!({"id":"question-1","result":{"answers":{
            "first":{"answers":["Yes"]},"second":{"answers":["Later"]},"skip":{"answers":[]}
        }}})
    );
    assert!(cards.ready().is_none());
    rpc["id"] = json!("externally-answered");
    assert!(cards.receive(&rpc));
    let key = requests.views(0)[0]["id"].as_str().unwrap().to_owned();
    assert!(cards.receive(&json!({"method":"serverRequest/resolved","params":{"threadId":"thread","requestId":"externally-answered"}})));
    assert!(requests.views(0).is_empty());
    assert!(requests
        .answer(&key, &json!({"kind":"answer","answers":{}}), 0)
        .is_err());
    assert!(cards.ready().is_none());
    rpc["params"]["questions"][1]["id"] = json!("first");
    assert!(!cards.receive(&rpc));
}

fn computer_form() -> Value {
    json!({"id":37,"method":ELICITATION,"params":{
        "threadId":"thread","turnId":"turn","serverName":"cua_repl","mode":"form",
        "message":"Allow Computer Use to use Calculator?",
        "requestedSchema":{"type":"object","properties":{}},
        "_meta":{"codex_approval_kind":"mcp_tool_call","connector_id":"computer-use",
            "persist":["session","always"],"riskLevel":"low","tool_name":"get_app_state",
            "tool_params":{"private":"must-not-sync"}}
    }})
}

#[test]
fn computer_use_never_auto_grants_or_remembers_a_decision() {
    let requests = Requests::default();
    requests.set_auto_approve(agent_hud_core::requests::AutoApprove::from_settings(
        &json!({"autoApprove":true}),
    ));
    for desktop in [true, false] {
        let mut cards = if desktop {
            Approvals::desktop(requests.clone(), "thread", "turn")
        } else {
            Approvals::new(requests.clone(), "thread", "turn")
        };
        for (choice, action, content) in [
            ("allow", "accept", json!({})),
            ("deny", "decline", Value::Null),
        ] {
            assert!(cards.receive(&computer_form()));
            assert!(cards.receive(&computer_form()));
            assert!(cards.ready().is_none());
            let views = requests.views(0);
            assert_eq!(views.len(), 1);
            let view = &views[0];
            assert_eq!(view["computerUseTurnId"], "turn");
            assert_eq!(view["toolName"], "Computer Use");
            assert_eq!(view["hudOnly"], !desktop);
            assert!(!view.to_string().contains("must-not-sync"));
            let id = view["id"].as_str().unwrap();
            assert!(requests.answer(id, &json!({"kind":"always"}), 0).is_err());
            requests.answer(id, &json!({"kind":choice}), 0).unwrap();
            let reply = cards.ready().unwrap();
            assert!(reply.steer.is_none());
            assert_eq!(
                reply.rpc,
                json!({"id":37,"result":{"action":action,"content":content,"_meta":null}})
            );
            assert!(requests.answer(id, &json!({"kind":"allow"}), 0).is_err());
        }
    }
}

#[test]
fn subscriber_ignores_other_clients_secrets_and_cancelled_forms() {
    let requests = Requests::default();
    let mut cards = Approvals::desktop(requests.clone(), "thread", "turn");
    for (key, value) in [
        ("serverName", json!("unrelated")),
        ("threadId", json!("other")),
        ("turnId", Value::Null),
        ("turnId", json!("old")),
        ("mode", json!("url")),
        ("mode", json!("openai/userVerification")),
        ("challenge", json!("private")),
        ("_meta", json!({"connector_id":"computer-use"})),
        (
            "requestedSchema",
            json!({"type":"object","properties":{"text":{"type":"string"}}}),
        ),
    ] {
        let mut rpc = computer_form();
        rpc["params"][key] = value;
        assert!(!cards.receive(&rpc));
    }
    assert!(!cards.receive(&ask(COMMAND, json!(42))));
    assert!(requests.views(0).is_empty());
    assert!(cards.receive(&computer_form()));
    let id = requests.views(0)[0]["id"].as_str().unwrap().to_owned();
    assert!(cards.receive(
        &json!({"method":"serverRequest/resolved","params":{"threadId":"thread","requestId":37}})
    ));
    assert!(requests.answer(&id, &json!({"kind":"allow"}), 0).is_err());
    assert!(cards.ready().is_none());
    assert!(cards.receive(&computer_form()));
    drop(cards);
    assert!(requests.views(0).is_empty());
}
