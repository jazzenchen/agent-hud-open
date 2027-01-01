use super::*;

const CASCADE: &str = "81ecaf0a-a36d-4f86-99c0-7b03633f3c54";

fn request() -> StartRequest {
    StartRequest {
        images: Vec::new(),
        provider: Provider::Antigravity,
        request_id: "c16ba816-9ab7-4173-92ae-fe78a3a574b5".into(),
        text: "Hello".into(),
        folder: "~/project".into(),
        title: None,
        model: Some("MODEL_PLACEHOLDER_M318".into()),
        reasoning_effort: None,
        app: None,
        permission: None,
    }
}

fn lost() -> Unanswered {
    Unanswered::Unconfirmed("connection closed".into())
}

#[test]
fn a_start_sends_project_then_prompt_on_one_endpoint() {
    let body = json!({
        "projectEnvConfig": {"projectId":"example","defaultProjectEnvironment":{}}
    });
    let mut calls = Vec::new();
    let receipt = start_with_endpoint(body.clone(), &request(), |method, params| {
        calls.push(method.to_owned());
        match method {
            "StartCascade" => {
                assert_eq!(params, &body);
                Ok(json!({"cascadeId": CASCADE}))
            }
            "SendUserCascadeMessage" => {
                assert_eq!(params["cascadeId"], CASCADE);
                assert_eq!(params["items"][0]["text"], "Hello");
                Ok(json!({}))
            }
            _ => panic!("unexpected method {method}"),
        }
    })
    .unwrap();
    assert_eq!(calls, ["StartCascade", "SendUserCascadeMessage"]);
    assert_eq!(receipt.session_id, Some(format!("antigravity:{CASCADE}")));
    assert_eq!(receipt.state, "started");
}

#[test]
fn a_start_with_no_answer_is_uncertain_and_never_sends_the_first_message() {
    let mut calls = 0;
    let error = start_with_endpoint(json!({}), &request(), |method, _| {
        calls += 1;
        assert_eq!(method, "StartCascade");
        Err(lost())
    })
    .unwrap_err();
    assert_eq!(error, Failure::AcceptanceUncertain);
    assert_eq!(calls, 1);
}

#[test]
fn a_start_keeps_the_id_when_the_first_message_is_unconfirmed() {
    let mut calls = Vec::new();
    let receipt = start_with_endpoint(json!({}), &request(), |method, _| {
        calls.push(method.to_owned());
        match method {
            "StartCascade" => Ok(json!({"cascadeId": CASCADE})),
            "SendUserCascadeMessage" => Err(lost()),
            _ => panic!("unexpected method {method}"),
        }
    })
    .unwrap();
    assert_eq!(calls, ["StartCascade", "SendUserCascadeMessage"]);
    assert_eq!(receipt.session_id, Some(format!("antigravity:{CASCADE}")));
    assert_eq!(receipt.state, "uncertain");
}

/// Unavailable lets a start go to the command line instead, so it is kept
/// for a request that never left.
#[test]
fn only_a_request_that_never_left_is_unavailable() {
    let ended = |how: Unanswered| {
        start_with_endpoint(json!({}), &request(), |_, _| Err(how.clone())).unwrap_err()
    };
    assert_eq!(
        ended(Unanswered::NotSent("no connection".into())),
        Failure::Unavailable("no connection".into())
    );
    assert_eq!(
        ended(Unanswered::Refused("Antigravity: not signed in".into())),
        Failure::Rejected("Antigravity: not signed in".into())
    );
    assert_eq!(ended(lost()), Failure::AcceptanceUncertain);
}

#[test]
fn a_message_that_left_is_uncertain_and_a_refusal_keeps_its_words() {
    assert_eq!(
        message_error(MessageError::from(lost())),
        Failure::AcceptanceUncertain
    );
    assert_eq!(
        message_error(MessageError::from(Unanswered::Refused(
            "Antigravity: busy".into()
        ))),
        Failure::Rejected("Antigravity: busy".into())
    );
    assert_eq!(
        message_error(MessageError::from(Unanswered::NotSent("closed".into()))),
        Failure::Unavailable("closed".into())
    );
}
