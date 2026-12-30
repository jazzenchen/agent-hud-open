//! Build display data locally. A reporter cannot set card routing or decision policy.
use agent_hud_core::{
    requests::{Requests, Ticket},
    StandardEvent,
};
use serde_json::{json, Value};
use std::path::Path;

fn required<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v[key].as_str().filter(|s| !s.trim().is_empty())
}
fn questions(input: &Value) -> Option<Vec<Value>> {
    let mut keys = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for item in input.as_array()? {
        let key = required(item, "answer_key")?;
        if !keys.insert(key) {
            return None;
        }
        let mut options = Vec::new();
        if let Some(list) = item.get("options") {
            for option in list.as_array()? {
                options.push(json!({"label":required(option,"label")?,"description":option["description"].as_str()}));
            }
        }
        rows.push(json!({"id":null,"answerKey":key,"question":required(item,"question")?,
            "header":item["header"].as_str().unwrap_or_default(),"multiSelect":item["multi_select"]==true,"options":options}));
    }
    (!rows.is_empty()).then_some(rows)
}

pub(crate) fn ask(data: &Path, source: &str, input: &Value, requests: &Requests) -> Option<Ticket> {
    let name = match super::registration(data, source)? {
        super::Agent::Claude(agent) => {
            return super::claude::ask(source, &agent.name, input, requests)
        }
        super::Agent::Manual(name) => name,
        super::Agent::ManualDetailed(agent) => agent.name,
    };
    if input["type"] != "session.request.opened" {
        return None;
    }

    let session = StandardEvent::custom_session(source, input)?;
    let native = required(input, "request_id")?;
    if native.len() > 256 || native.chars().any(char::is_control) {
        return None;
    }
    let body = &input["request"];
    let title = required(body, "title")?;
    let kind = required(input, "kind")?;
    let now = super::super::now_ms();
    let mut view = json!({
        "source":source,"vendor":name,"sessionId":session,"kind":kind,
        "title":title,"summary":body["summary"].as_str().unwrap_or(title),
        "toolName":input["tool"].as_str().unwrap_or_default(),"turnId":input["turn_id"].as_str(),
        "createdAt":agent_hud_agents::iso(now),"hudOnly":true,"deniesWithReply":true,"allowsAlways":false,
        "questions":[],"suggestions":[],"answersQuestion":kind=="question","answersPlan":kind=="plan",
        "input":body["input"].as_str().unwrap_or_default()
    });
    match kind {
        "question" => view["questions"] = json!(questions(&body["questions"])?),
        "plan" => view["plan"] = json!(required(body, "plan")?),
        "permission" => {}
        _ => return None,
    }
    for field in ["detail", "cwd", "path", "removed", "added"] {
        if let Some(value) = body[field].as_str() {
            view[field] = json!(value);
        }
    }
    requests.register_native_held(format!("custom:{}", json!([session, native])), view, now)
}

#[test]
fn question_and_plan_follow_native_decision_validation() {
    let dir = tempfile::tempdir().unwrap();
    let data = &dir.path().join("private/data");
    crate::os::private_directory(data.parent().unwrap()).unwrap();
    super::settings(data, &json!({"change":{"id":"custom-demo","name":"Demo"}})).unwrap();
    let requests = Requests::default();
    for (kind, body, decision) in [
        (
            "question",
            json!({"title":"Pick","questions":[{"answer_key":"q","question":"Which?","options":[{"label":"A"}]}]}),
            json!({"kind":"answer","answers":{"q":{"selected":["A"]}}}),
        ),
        (
            "plan",
            json!({"title":"Plan","plan":"Check tests"}),
            json!({"kind":"approve_plan","acceptEdits":false}),
        ),
    ] {
        let input = json!({"type":"session.request.opened","kind":kind,"request_id":kind,"session_id":"s","request":body});
        let ticket = ask(data, "custom-demo", &input, &requests).unwrap();
        assert!(ask(data, "custom-demo", &input, &requests).is_none());
        let now = super::super::now_ms();
        assert!(requests
            .answer(&ticket.id, &json!({"kind":"allow"}), now)
            .is_err());
        requests.answer(&ticket.id, &decision, now).unwrap();
        assert_eq!(ticket.response.try_recv().unwrap(), Some(decision));
    }
}
