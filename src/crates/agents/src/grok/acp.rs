//! Grok CLI 1.0.122, ACP v1 over stdio. The session id is shared by
//! session/new, session/resume, the hooks and the persisted update stream.
use crate::acp::{Acp, Asked};
use crate::{PerOs, Support};

pub fn session(raw: &str) -> String {
    format!("grok:{raw}")
}

pub fn server_session(session: &str) -> &str {
    session.strip_prefix("grok:").unwrap_or(session)
}

fn options(asked: &Asked) -> Vec<(&'static str, String)> {
    [
        ("model", asked.model),
        ("reasoning_effort", asked.effort),
        ("mode", asked.permission),
    ]
    .into_iter()
    .filter_map(|(id, value)| Some((id, value?.to_owned())))
    .collect()
}

pub static ACP: Acp = Acp {
    name: "Grok CLI",
    arguments: &["agent", "stdio"],
    server_session,
    session,
    stale: None,
    in_use: None,
    v1: true,
    driven: PerOs {
        macos: Support::Verified(()),
        windows: Support::Unverified(()),
        linux: Support::Unverified(()),
    },
    environment: &[],
    oldest: None,
    stays: None,
    lock: None,
    command_line: crate::acp::first_found,
    options,
    sign_in: Some(&["login"]),
    always: false,
    question: crate::acp::no_question,
    failure: crate::acp::no_failure,
};

/// Grok's question API addresses answers by the exact text. Do not show
/// an unanswerable or ambiguous card. The client expects every answer.
pub fn questions(input: &serde_json::Value) -> Option<Vec<serde_json::Value>> {
    let mut keys = std::collections::HashSet::new();
    let mut texts = std::collections::HashSet::new();
    crate::hooks::request::questions(input)?
        .iter()
        .map(|q| {
            let item = q.card();
            let key = item["answerKey"].as_str()?;
            let text = item["question"].as_str()?;
            (!key.trim().is_empty() && keys.insert(key.to_owned()) && texts.insert(text.to_owned()))
                .then_some(item)
        })
        .collect()
}

pub fn answers(
    input: &serde_json::Value,
    decision: &serde_json::Value,
) -> Option<serde_json::Value> {
    use serde_json::json;
    let mut replies = serde_json::Map::new();
    for q in questions(input)? {
        let answer = decision["answers"].get(q["answerKey"].as_str()?)?;
        let words = crate::hooks::request::answer_text(answer).ok()?;
        replies.insert(q["question"].as_str()?.into(), json!(words));
    }
    Some(json!({"outcome":"accepted","answers":replies,"partial_answers":{}}))
}

pub fn plan(decision: &serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::json;
    match decision["kind"].as_str()? {
        "approve_plan" => Some(json!({"outcome":"approved"})),
        "keep_planning" => {
            let mut reply = json!({"outcome":"cancelled"});
            if let Some(message) = crate::text(&decision["message"]) {
                reply["feedback"] = json!(message);
            }
            Some(reply)
        }
        _ => None,
    }
}
