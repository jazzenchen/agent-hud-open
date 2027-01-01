use super::hand_over_tests::{helper, Computer};
use crate::delivery::{hook_session_key, Provider};
use serde_json::json;
use std::time::SystemTime;

#[test]
fn grok_shutdown_and_helper_stops_cannot_consume_the_terminals_message() {
    let computer = Computer::new();
    let raw = "2269bea1-0dfc-466b-a06b-8556241e0860";
    let key = hook_session_key(Provider::Grok, &format!("grok:{raw}")).unwrap();
    computer.leave(&key, &["next", "later"]);
    let stop = |payload, above: &[&str]| computer.completion("grok-cli", payload, above);
    let mut payload = json!({"hook_event_name":"Stop","hookEventName":"stop","session_id":raw,"cwd":"/w","reason":"shutdown","stop_hook_active":false});
    assert!(stop(payload.clone(), &["/bin/grok"])["decision"].is_null());
    payload["promptId"] = json!("real-prompt");
    payload["reason"] = json!("end_turn");
    assert!(stop(payload.clone(), &["/bin/grok", &helper("/bin")])["decision"].is_null());
    assert_eq!(
        stop(payload.clone(), &["/bin/grok"]),
        json!({"decision":"block","reason":"next"})
    );
    payload["stop_hook_active"] = json!(true);
    assert!(stop(payload, &["/bin/grok"])["decision"].is_null());
    let queued = computer
        .channel()
        .take_next(&key, SystemTime::now())
        .unwrap();
    assert_eq!(queued.unwrap().1, "later");
}

#[test]
fn late_grok_cancellation_never_ends_a_new_turn_or_takes_its_message() {
    let computer = Computer::new();
    let source = "grok-cli";
    let raw = "2269bea1-0dfc-466b-a06b-8556241e0860";
    let key = hook_session_key(Provider::Grok, &format!("grok:{raw}")).unwrap();
    computer.leave(&key, &["waiting"]);
    let hook = |event, turn| {
        let payload = json!({"session_id":raw,"hook_event_name":event,"promptId":turn,"prompt":"words","cwd":"/w"});
        let response = computer.completion(source, payload, &["/bin/grok"]);
        assert!(response["decision"].is_null());
    };
    hook("UserPromptSubmit", "current");
    hook("StopCancelled", "earlier");
    hook("Stop", "earlier");
    let read = || {
        let records = std::fs::read_dir(computer.data().join("hooks/inbox")).unwrap();
        records
            .flatten()
            .filter_map(|e| super::inbox::read(&e.path()))
            .map(|(e, _)| e)
            .find(|e| e.kind == "session-observation")
            .unwrap()
            .data
    };
    assert_eq!(read()["state"], "running");
    hook("StopCancelled", "current");
    assert_eq!(read()["state"], "ended");
    assert_eq!(read()["outcome"], "interrupted");
    hook("Stop", "current");
    hook("UserPromptSubmit", "later");
    hook("StopFailure", "later");
    assert_eq!(read()["outcome"], "failed");
    assert!(computer.completions().is_empty());
    assert_eq!(
        computer
            .channel()
            .take_next(&key, SystemTime::now())
            .unwrap()
            .unwrap()
            .1,
        "waiting"
    );
}

#[test]
fn grok_notifications_without_a_turn_cannot_reopen_a_completed_prompt() {
    let computer = Computer::new();
    let raw = "2269bea1-0dfc-466b-a06b-8556241e0860";
    let payload =
        |name| json!({"session_id":raw,"hook_event_name":name,"promptId":"one","cwd":"/w"});
    for name in ["UserPromptSubmit", "Stop"] {
        computer.completion("grok-cli", payload(name), &["/bin/grok"]);
    }
    let mut notice = json!({"session_id":raw,"hook_event_name":"Notification","notificationType":"permission_prompt"});
    let mut event =
        agent_hud_agents::parse_event("grok-cli", "--completion-hook", &notice, super::now_ms())
            .unwrap()
            .unwrap();
    assert!(!super::grok::current(&computer.data(), &mut event));
    let mut new = payload("UserPromptSubmit");
    new["promptId"] = json!("two");
    computer.completion("grok-cli", new, &["/bin/grok"]);
    notice["notificationType"] = json!("elicitation_dialog");
    let mut event =
        agent_hud_agents::parse_event("grok-cli", "--completion-hook", &notice, super::now_ms())
            .unwrap()
            .unwrap();
    assert!(super::grok::current(&computer.data(), &mut event));
    assert_eq!(event.data["turnId"], "two");
}
