use super::*;

#[test]
fn an_unmatched_completion_preserves_ambiguous_senders() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let input = json!({"to":"x","text":"hi"});
    let payload = |session: &str, id: &str, event: &str| {
        json!({
            "hook_event_name":event, "session_id":session, "tool_name":"mcp__agent-hud__send_message",
            "tool_use_id":id, "tool_input":input
        })
    };
    let now = SystemTime::UNIX_EPOCH + Duration::from_millis(1_760_000_000_000);
    let caller = || crate::hooks::mailbox::caller(&data, 5759, "send_message", &input, now);
    record_at(&data, &ancestors, payload("a", "call-a", "PreToolUse"));
    record_at(&data, &ancestors, payload("b", "call-b", "PreToolUse"));
    assert_eq!(caller(), None);
    clear(
        &data,
        "workbuddy",
        &payload("a", "call-old", "PostToolUseFailure"),
    );
    assert_eq!(wrote(&data, 5759).len(), 2);
    assert_eq!(
        caller(),
        None,
        "an unrelated completion must not turn an ambiguous call into a named sender"
    );
}

#[test]
fn identical_arguments_with_distinct_ids_clear_independently() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let mut first = json!({"session_id":"a","tool_name":"mcp__agent-hud__send_message","tool_use_id":"call-1","tool_input":{"to":"x","text":"hi"},"hook_event_name":"PreToolUse"});
    let mut second = first.clone();
    second["tool_use_id"] = json!("call-2");
    record_at(&data, &ancestors, first.clone());
    record_at(&data, &ancestors, second);
    first["hook_event_name"] = json!("PostToolUse");
    clear(&data, "workbuddy", &first);
    assert_eq!(wrote(&data, 5759).len(), 1);
    assert!(named(&data, "call-1").is_empty());
    assert_eq!(named(&data, "call-2").len(), 3);
}
