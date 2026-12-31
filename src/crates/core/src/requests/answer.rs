//! Answering a waiting request: checking the decision against its card, and
//! sending it to the client that waits.
use super::{Content, Requests};
use crate::l10n::tr;
use serde_json::Value;
use std::sync::PoisonError;

impl Requests {
    /// The card of the request `id` while it waits, once `decision` is one it
    /// takes; nothing is answered. Lets an adapter act on the answer before
    /// the card goes, and keep it waiting when the client refuses.
    pub fn checked(&self, id: &str, decision: &Value, now_ms: i64) -> Result<Value, String> {
        self.expire(now_ms);
        let state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        let item = state
            .pending
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| tr!("This request is no longer waiting"))?;
        let view = item.view();
        validate_native_decision(&view, decision)?;
        Ok(view)
    }
    pub fn answer(&self, id: &str, decision: &Value, now_ms: i64) -> Result<(), String> {
        self.answer_by(id, decision, now_ms, "hud")
    }
    pub(crate) fn answer_by(
        &self,
        id: &str,
        decision: &Value,
        now_ms: i64,
        by: &'static str,
    ) -> Result<(), String> {
        self.expire(now_ms);
        let delivered = {
            let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            let index = state
                .pending
                .iter()
                .position(|p| p.id == id)
                .ok_or_else(|| tr!("This request is no longer waiting"))?;
            let response = match &state.pending[index].content {
                Content::Hook(request) => {
                    validate_native_decision(
                        &request.view(id, state.pending[index].created_ms),
                        decision,
                    )?;
                    request.response(decision)?
                }
                Content::Native(view) => {
                    if view["answered"] == true {
                        return Err(tr!("This request is no longer waiting"));
                    }
                    validate_native_decision(view, decision)?;
                    (decision.get("kind").and_then(Value::as_str) != Some("leave"))
                        .then(|| decision.clone())
                }
            };
            state.revision = state.revision.wrapping_add(1);
            // A card that shows what comes of the answer (`stays`) is its
            // adapter's to take away (`settle_native`); nothing answers it
            // twice.
            let super::State {
                pending,
                events,
                dismissed,
                ..
            } = &mut *state;
            let item = &mut pending[index];
            let shows = matches!(&item.content, Content::Native(view) if view["stays"] == true && response.is_some());
            // This is an unbounded channel. Its send never waits for the client.
            let delivered = item.sender.send(response).is_ok();
            let end = if delivered {
                super::End::Answered {
                    by,
                    decision: decision["kind"].as_str().expect("validated decision"),
                }
            } else {
                super::End::Disconnected
            };
            events.record(item, now_ms, Some(end));
            if shows {
                if let Content::Native(view) = &mut item.content {
                    view["answered"] = Value::Bool(true);
                }
            } else {
                if matches!(&item.content, Content::Native(_)) {
                    dismissed.insert(id.into());
                }
                pending.remove(index);
            }
            delivered
        };
        self.wake();
        if delivered {
            Ok(())
        } else {
            Err(tr!(
                "The client stopped waiting before this answer was delivered"
            ))
        }
    }
}
fn validate_native_decision(view: &Value, decision: &Value) -> Result<(), String> {
    let kind = decision
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("Decision kind is required")?;
    let request = view
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("permission");
    let allowed = match kind {
        "leave" => true,
        "allow" => request == "permission",
        // With words, a denial that tells the agent what to do instead.
        "deny" => {
            request == "permission"
                && decision
                    .get("message")
                    .is_none_or(|v| v.is_null() || v.is_string())
        }
        "always" => {
            request == "permission"
                && view.get("allowsAlways").and_then(Value::as_bool) == Some(true)
        }
        "answer" if request == "question" && view["answersQuestion"] != false => {
            return validate_native_answers(view, decision)
        }
        // Sessions an agent proposed to archive, or some of them.
        "archive" => {
            let listed = view["archive"]["sessions"].as_array();
            let named = decision["sessions"].as_array();
            named.zip(listed).is_some_and(|(named, listed)| {
                let known = |one: &Value| {
                    listed
                        .iter()
                        .any(|row| row["source"] == one["source"] && row["id"] == one["id"])
                };
                !named.is_empty() && named.iter().all(known)
            })
        }
        "approve_plan" => {
            request == "plan"
                && view["answersPlan"] != false
                && decision.get("acceptEdits").is_none_or(Value::is_boolean)
        }
        "keep_planning" => {
            request == "plan"
                && view["answersPlan"] != false
                && decision.get("message").is_none_or(Value::is_string)
        }
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err("This decision is not supported by this request".into())
    }
}

fn validate_native_answers(view: &Value, decision: &Value) -> Result<(), String> {
    let answers = decision["answers"]
        .as_object()
        .ok_or("Answers must be an object")?;
    let questions = view["questions"]
        .as_array()
        .ok_or("This request has no questions")?;
    for (key, answer) in answers {
        let question = questions
            .iter()
            .find(|question| question["answerKey"] == *key)
            .ok_or("Unknown answer key")?;
        let answer = answer.as_object().ok_or("Answer must be an object")?;
        let selected = match answer.get("selected") {
            Some(value) => value
                .as_array()
                .ok_or("Selected options must be an array")?
                .iter()
                .map(|value| value.as_str().ok_or("Selected options must be strings"))
                .collect::<Result<Vec<_>, _>>()?,
            None => vec![],
        };
        let options = question["options"].as_array();
        if selected.iter().any(|selected| {
            !options
                .is_some_and(|options| options.iter().any(|option| option["label"] == *selected))
        }) {
            return Err("Unknown question option".into());
        }
        if question["multiSelect"] != true && selected.len() > 1 {
            return Err("This question allows one choice".into());
        }
        let custom = match answer.get("custom") {
            None | Some(Value::Null) => "",
            Some(value) => value.as_str().ok_or("Custom answer must be text")?,
        };
        if question["allowsCustom"] == false && !custom.trim().is_empty() {
            return Err("This question only accepts its offered choices".into());
        }
        if selected.is_empty() && custom.trim().is_empty() {
            return Err("Answer cannot be empty".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_native_decision;
    use serde_json::json;

    #[test]
    fn a_claude_hook_delivers_answers_by_text_and_omits_skipped_parts() {
        let requests = super::Requests::default();
        let question = |source: &str, second: &str| {
            agent_hud_agents::parse_request(
                source,
                &json!({
                    "session_id":"s","tool_name":"AskUserQuestion","tool_input":{"questions":[
                        {"id":"first","question":"Pick","options":[{"label":"A"}]},
                        {"id":"second","question":second,"options":[{"label":"B"}]}
                    ]}
                }),
            )
            .unwrap()
            .unwrap()
        };
        let ticket = requests.register(question("claude", "Why?"), 1);
        assert_eq!(requests.views(1)[0]["allowsSkip"], true);
        let decision = json!({"kind":"answer","answers":{"second":{"custom":"Later"}}});
        requests.answer(&ticket.id, &decision, 2).unwrap();
        let native = ticket.response.try_recv().unwrap().unwrap();
        assert_eq!(
            native["hookSpecificOutput"]["decision"]["updatedInput"]["answers"],
            json!({"Why?":"Later"})
        );
        for unbound in [question("claude", "Pick"), question("devin", "Why?")] {
            let ticket = requests.register(unbound, 3);
            assert!(requests.answer(&ticket.id, &decision, 4).is_err());
            requests.cancel(&ticket.id);
        }
    }

    #[test]
    fn a_proposal_to_archive_takes_the_sessions_it_lists_and_no_others() {
        let card = json!({"kind":"question","questions":[],"archive":{"sessions":[
            {"source":"claude","id":"a"},{"source":"codex","id":"b"}]}});
        let archive = |sessions| json!({"kind":"archive","sessions":sessions});
        let b = json!({"source":"codex","id":"b"});
        assert!(validate_native_decision(&card, &archive(json!([b]))).is_ok());
        assert!(validate_native_decision(&card, &archive(json!([]))).is_err());
        let other = json!([b, {"source":"claude","id":"b"}]);
        assert!(validate_native_decision(&card, &archive(other)).is_err());
        let question = json!({"kind":"question"});
        assert!(validate_native_decision(&question, &archive(json!([b]))).is_err());
    }

    /// A denial may carry the user's reply as text; anything else in its
    /// place is refused, and so is a reply to what is not a call.
    #[test]
    fn a_denial_takes_an_optional_reply_in_words() {
        let call = json!({"kind": "permission"});
        for decision in [
            json!({"kind": "deny"}),
            json!({"kind": "deny", "message": null}),
            json!({"kind": "deny", "message": "Use the staging database instead."}),
        ] {
            assert_eq!(validate_native_decision(&call, &decision), Ok(()));
        }
        assert!(validate_native_decision(&call, &json!({"kind": "deny", "message": 42})).is_err());
        let question = json!({"kind": "question"});
        assert!(
            validate_native_decision(&question, &json!({"kind": "deny", "message": "No."}))
                .is_err()
        );
    }
}
