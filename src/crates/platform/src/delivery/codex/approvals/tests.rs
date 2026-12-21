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
        cards.ready().unwrap().1,
        json!({"id":7,"result":{"decision":"accept"}})
    );
    assert_eq!(
        cards.ready().unwrap().1,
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
        cards.ready().unwrap().1,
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
        cards.ready().unwrap().1["result"],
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
