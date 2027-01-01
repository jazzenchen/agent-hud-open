use crate::{iso, LiveLog};
use serde_json::{json, Value};

const NOW: i64 = 1_798_537_072_000;

fn event(log: &mut LiveLog, ms: i64, payload: Value) {
    log.codex(&json!({"timestamp":iso(NOW + ms),"type":"event_msg","payload":payload}));
}

fn response(log: &mut LiveLog, ms: i64, payload: Value) {
    log.codex(&json!({"timestamp":iso(NOW + ms),"type":"response_item","payload":payload}));
}

fn started() -> LiveLog {
    let mut log = LiveLog::default();
    event(&mut log, 0, json!({"type":"task_started","turn_id":"t"}));
    log
}

fn ask(log: &mut LiveLog, id: &str, questions: Value) {
    event(
        log,
        782,
        json!({"type":"item_completed","turn_id":"t","item":{
            "type":"AgentMessage","id":id,"phase":"final_answer","delivery":"async",
            "questions":questions,"content":[{"type":"Text","text":"Choose a route."}]
        }}),
    );
}

fn user(log: &mut LiveLog, ms: i64, text: &str) {
    event(
        log,
        ms,
        json!({"type":"item_completed","turn_id":"t","item":{
            "type":"UserMessage","content":[{"type":"text","text":text}]
        }}),
    );
}

fn reply(log: &mut LiveLog, ms: i64, answers: Value) {
    user(
        log,
        ms,
        &format!(
            "<send_user_message_question_reply>\n{answers}\n</send_user_message_question_reply>\n"
        ),
    );
}

fn requests(log: &LiveLog, ms: i64) -> Value {
    log.facts("s", "codex", NOW + ms, None).unwrap()["requests"].clone()
}

#[test]
fn async_question_outlives_the_tool_result_and_following_work() {
    let mut log = started();
    response(
        &mut log,
        631,
        json!({"type":"function_call","name":"request_user_input_async","call_id":"call_1"}),
    );
    ask(
        &mut log,
        "call_1",
        json!([{"title":"Which route?","options":["A","B"]}]),
    );
    let key = r#"["request_user_input_async","call_1",0]"#;
    let pending = requests(&log, 782);
    assert!(log.final_answer.is_none());
    assert_eq!(
        pending,
        json!([{"id":format!("log:codex:s:{key}"),"kind":"question","sessionId":"s","at":iso(NOW+782),"itemId":"call_1","questionItemId":key,"isBlocking":false,
            "questions":[{"question":"Which route?","options":["A","B"],"itemId":"call_1"}]}])
    );
    response(
        &mut log,
        1103,
        json!({"type":"function_call_output","call_id":"call_1","output":r#"{"accepted":true}"#}),
    );
    response(
        &mut log,
        1200,
        json!({"type":"custom_tool_call","name":"exec","call_id":"work"}),
    );
    user(&mut log, 1500, "An unrelated correction");
    assert_eq!(log.session_state(NOW + 194_000, "codex", None), "waiting");
    assert_eq!(requests(&log, 194_000), pending);
    assert!(log.asked_since(NOW));
    let encoded = serde_json::to_string(&log).unwrap();
    assert!(!encoded.contains("Which route?"));
    let mut restored: LiveLog = serde_json::from_str(&encoded).unwrap();
    assert!(restored.keep_words(&log));
    let mut log = restored;
    assert_eq!(requests(&log, 194_000), pending);
    reply(
        &mut log,
        194_490,
        json!([{"questionItemId":key,"question":"Which route?","answer":"A"}]),
    );
    assert_eq!(requests(&log, 194_490), json!([]));
    assert_eq!(log.session_state(NOW + 194_490, "codex", None), "running");
    assert!(!log.asked_since(NOW));
    assert_eq!(log.activity.unwrap().calls[0].id, "work");
}

#[test]
fn async_replies_only_settle_the_matching_questions() {
    let mut log = started();
    ask(
        &mut log,
        "batch",
        json!([{"title":"Same?"},{"title":"Same?"}]),
    );
    ask(&mut log, "other", json!([{"title":"Same?"}]));
    ask(&mut log, "other", json!([{"title":"Same?"}]));
    let answer = |id, index, text| json!({"questionItemId":json!(["request_user_input_async",id,index]).to_string(),"question":"Same?","answer":text});
    let all = requests(&log, 800);
    assert_eq!(all.as_array().unwrap().len(), 3);
    reply(&mut log, 900, answer("batch", 1, " "));
    reply(&mut log, 1000, answer("missing", 0, "yes"));
    user(
        &mut log,
        1100,
        "<send_user_message_question_reply>bad json</send_user_message_question_reply>",
    );
    assert_eq!(requests(&log, 1100), all);
    reply(&mut log, 1200, answer("batch", 1, "yes"));
    assert_eq!(requests(&log, 1200), json!([all[0], all[2]]));
    reply(
        &mut log,
        1300,
        json!([answer("batch", 0, "no"), answer("other", 0, "yes")]),
    );
    assert_eq!(requests(&log, 1300), json!([]));
}

#[test]
fn completed_turn_keeps_its_question_until_answered_or_superseded() {
    let mut log = started();
    ask(&mut log, "a", json!([{"title":"Continue?"}]));
    event(
        &mut log,
        1000,
        json!({"type":"task_complete","turn_id":"t"}),
    );
    let later = 3_600_000;
    assert_eq!(log.session_state(NOW + later, "codex", None), "waiting");
    assert_eq!(requests(&log, later).as_array().unwrap().len(), 1);
    let mut next = log.clone();
    event(
        &mut next,
        later,
        json!({"type":"task_started","turn_id":"next"}),
    );
    assert_eq!(requests(&next, later), json!([]));
    reply(
        &mut log,
        later,
        json!({"questionItemId":r#"["request_user_input_async","a",0]"#,"question":"Continue?","answer":"yes"}),
    );
    assert_eq!(log.session_state(NOW + later, "codex", None), "idle");
}

#[test]
fn cancelled_turns_and_synchronous_tools_leave_no_async_question() {
    let mut log = started();
    response(
        &mut log,
        100,
        json!({"type":"function_call","name":"functions.request_user_input","call_id":"sync"}),
    );
    assert_eq!(log.session_state(NOW + 100, "codex", None), "waiting");
    response(
        &mut log,
        200,
        json!({"type":"function_call_output","call_id":"sync","output":"done"}),
    );
    assert_eq!(log.session_state(NOW + 200, "codex", None), "running");
    ask(&mut log, "a", json!([{"title":"Continue?"}]));
    let mut failed = log.clone();
    event(
        &mut failed,
        900,
        json!({"type":"task_complete","turn_id":"t","error":"failed"}),
    );
    assert_eq!(requests(&failed, 900), json!([]));
    event(
        &mut log,
        900,
        json!({"type":"turn_aborted","turn_id":"t","reason":"interrupted"}),
    );
    assert_eq!(requests(&log, 900), json!([]));
}

#[test]
fn asynchronous_and_blocking_questions_keep_separate_lifetimes() {
    let mut log = started();
    ask(&mut log, "first", json!([{"title":"Continue?"}]));
    response(
        &mut log,
        900,
        json!({"type":"function_call","name":"request_user_input","call_id":"sync",
        "arguments":json!({"questions":[{"question":"Pick","options":[{"label":"left"}]},{"question":"Private","isSecret":true}]}).to_string()}),
    );
    let both = requests(&log, 900);
    assert_eq!(
        both[0]["questions"],
        json!([{"question":"Pick","options":["left"]}])
    );
    assert_ne!(both[0]["isBlocking"], false);
    assert_eq!(both[1]["isBlocking"], false);
    response(
        &mut log,
        1000,
        json!({"type":"function_call_output","call_id":"sync"}),
    );
    assert_eq!(requests(&log, 1000), json!([both[1]]));
}
