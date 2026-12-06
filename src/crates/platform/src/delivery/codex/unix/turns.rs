//! What a turn Codex's shared daemon starts carries of a message: its words
//! and pictures, and the model, thinking and permission level it names.
use super::*;

/// A message's input for `turn/start` or `turn/steer`: its words, then each
/// picture as one, which Codex shows the model (`localImage`).
pub(super) fn turn_input(request: &SendRequest) -> serde_json::Value {
    let mut input = vec![serde_json::json!({"type":"text","text":request.text,"text_elements":[]})];
    for image in &request.images {
        input.push(serde_json::json!({"type":"localImage","path":image}));
    }
    serde_json::Value::Array(input)
}

/// What a message names for its turn and those after it: its model,
/// thinking level and permission level, as `turn/start` takes them. A
/// permission level is one of Codex's own presets
/// (`SessionStarts::permission_levels`), asking before anything more.
pub(super) fn turn_choices(params: &mut serde_json::Value, request: &SendRequest) {
    if let Some(model) = &request.model {
        params["model"] = serde_json::json!(model);
    }
    if let Some(effort) = &request.reasoning_effort {
        params["effort"] = serde_json::json!(effort);
    }
    let chosen = match request.permission.as_deref() {
        Some("read-only") => Some(("on-request", serde_json::json!({"type":"readOnly"}))),
        Some("auto") => Some(("on-request", serde_json::json!({"type":"workspaceWrite"}))),
        Some("full-access") => Some(("never", serde_json::json!({"type":"dangerFullAccess"}))),
        _ => None,
    };
    if let Some((approval, sandbox)) = chosen {
        params["approvalPolicy"] = serde_json::json!(approval);
        params["sandboxPolicy"] = sandbox;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> SendRequest {
        SendRequest {
            provider: Provider::Codex,
            session_id: "s".into(),
            request_id: "r".into(),
            text: "look".into(),
            form: PromptForm::Own,
            operation: Operation::Start,
            expected_turn_id: None,
            model: Some("gpt-5.5".into()),
            reasoning_effort: Some("high".into()),
            permission: Some("read-only".into()),
            images: vec![std::env::temp_dir().join("shot.png")],
        }
    }

    /// A message's choices and pictures go with its turn as Codex takes them.
    #[test]
    fn a_turn_carries_the_messages_choices_and_pictures() {
        let request = request();
        let input = turn_input(&request);
        assert_eq!(
            input[1],
            serde_json::json!({"type":"localImage","path":std::env::temp_dir().join("shot.png")})
        );
        let mut params = serde_json::json!({});
        turn_choices(&mut params, &request);
        assert_eq!(params["model"], "gpt-5.5");
        assert_eq!(params["effort"], "high");
        assert_eq!(params["approvalPolicy"], "on-request");
        assert_eq!(
            params["sandboxPolicy"],
            serde_json::json!({"type":"readOnly"})
        );
        // Full access is no level of ours.
        let mut params = serde_json::json!({});
        turn_choices(
            &mut params,
            &SendRequest {
                permission: Some("danger".into()),
                ..request
            },
        );
        assert!(params.get("sandboxPolicy").is_none());
    }
}
