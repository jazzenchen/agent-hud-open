//! Apply and verify model and effort on the managed Claude stream.
use super::*;

fn model_applied(asked: &str, actual: &Value) -> bool {
    // Claude resolves its aliases through account and provider settings.
    actual.as_str().is_some_and(|model| {
        !model.is_empty()
            && (matches!(asked, "opus" | "sonnet" | "haiku" | "default" | "fable")
                || asked.eq_ignore_ascii_case(model))
    })
}

// Keep settings on the same stream as the user message. A control response
// acknowledges settings only, never acceptance of the following prompt.
pub(super) fn configure(
    io: &mut StdioServer,
    id: &str,
    state: &mut State,
    r: &SendRequest,
    deadline: Instant,
) -> Result<()> {
    if r.model.is_none() && r.reasoning_effort.is_none() {
        return Ok(());
    }
    let mut settings = json!({});
    if let Some(model) = &r.model {
        settings["model"] = json!(model);
    }
    if let Some(level) = &r.reasoning_effort {
        settings["effortLevel"] = json!(level);
        // A user-configured environment default otherwise wins over effortLevel.
        // This overlay is scoped to this stream, never the user's settings file.
        settings["env"] = json!({"CLAUDE_CODE_EFFORT_LEVEL":level});
    }
    let mut control = |request: Value| -> Result<Value> {
        let key = uuid::Uuid::new_v4().to_string();
        io.post(
            json!({"type":"control_request","request_id":key,"request":request}),
            deadline,
        )?;
        loop {
            let event = io
                .frame(deadline.saturating_duration_since(Instant::now()))?
                .ok_or(Failure::TimedOut)?;
            verify(id, &event)?;
            state.observe(&event);
            if state.active.is_some() {
                return Err(Failure::Rejected("Claude turn still running".into()));
            }
            if event["type"] == "control_response" && event["response"]["request_id"] == key {
                if event["response"]["subtype"] != "success" {
                    return Err(Failure::Rejected("Claude refused session settings".into()));
                }
                return Ok(event["response"]["response"]["applied"].clone());
            }
            if Instant::now() >= deadline {
                return Err(Failure::TimedOut);
            }
        }
    };
    control(json!({"subtype":"apply_flag_settings","settings":settings}))?;
    let applied = control(json!({"subtype":"get_settings"}))?;
    if r.reasoning_effort
        .as_deref()
        .is_some_and(|e| applied["effort"].as_str() != Some(e))
        || r.model
            .as_deref()
            .is_some_and(|asked| !model_applied(asked, &applied["model"]))
    {
        return Err(Failure::Rejected(
            "Claude did not apply the requested model or effort".into(),
        ));
    }
    Ok(())
}

#[test]
fn checks_full_ids_and_resolved_aliases() {
    assert!(model_applied("sonnet", &json!("provider-sonnet")));
    assert!(!model_applied("my-model", &json!("other")));
    assert!(!model_applied("sonnet", &Value::Null));
}
