use crate::{by_id, parse_observation};
use serde_json::json;

#[test]
fn gemini_web_is_an_observer_client_with_no_log_of_its_own() {
    let agent = by_id("gemini-web").expect("Gemini Web is registered");
    assert_eq!(agent.name, "Gemini Web");
    assert!(
        !agent.sessions,
        "its sessions come from the bridge's turn records"
    );
    assert!(agent.hooks.is_none());
    let observer = agent
        .observer
        .expect("the bridge records turns as an observer");
    assert!(observer.body.starts_with(observer.marker));
    assert!(observer.body.contains("/*agent-hud:channel*/ null"));
    assert!(observer.states);
    assert_eq!(observer.at_key, "observedAtMs");
}

#[test]
fn the_bridge_records_read_as_turns_of_their_conversation() {
    let running = json!({
        "version": 1,
        "sessionID": "gemini-web:3f2a1b0c9d8e7f6a",
        "title": "方案评审",
        "model": "Gemini",
        "turnID": "t-1",
        "state": "running",
        "startedAtMs": 1_000,
        "observedAtMs": 1_000,
        "delivered": "m-0123456789ab"
    });
    let event = parse_observation("gemini-web", &running).unwrap();
    assert_eq!(event.session_id, "gemini-web:3f2a1b0c9d8e7f6a");
    assert_eq!(event.kind, "session-observation");
    assert_eq!(event.data["state"], "running");
    assert_eq!(event.data["title"], "方案评审");
    assert_eq!(event.data["delivered"], "m-0123456789ab");

    let mut done = running.clone();
    done["state"] = json!("completed");
    done["observedAtMs"] = json!(2_000);
    done["message"] = json!("结论：可以合并。");
    let event = parse_observation("gemini-web", &done).unwrap();
    assert_eq!(event.data["state"], "completed");
    assert_eq!(event.data["outcome"], "completed");
    assert_eq!(event.data["message"], "结论：可以合并。");

    // A message the bridge took and could not put to Gemini ends the turn.
    let mut failed = running.clone();
    failed["state"] = json!("ended");
    failed["stopReason"] = json!("error");
    failed["observedAtMs"] = json!(1_500);
    let event = parse_observation("gemini-web", &failed).unwrap();
    assert_eq!(event.data["outcome"], "failed");

    // The words that began the turn tell Agent HUD's message from the
    // person's own, kept to 8 KiB without splitting a character.
    let mut prompted = running.clone();
    prompted["prompt"] = json!("[Agent HUD · from Codex · 审 · m-0123456789ab]\n请评审");
    let event = parse_observation("gemini-web", &prompted).unwrap();
    assert!(event.data["prompt"]
        .as_str()
        .unwrap()
        .contains("· m-0123456789ab]"));
    prompted["prompt"] = json!("字".repeat(5_000));
    let event = parse_observation("gemini-web", &prompted).unwrap();
    let kept = event.data["prompt"].as_str().unwrap();
    assert!(kept.len() <= 8 * 1024 && kept.chars().all(|c| c == '字'));

    // A record naming another client's session is never this client's.
    let mut other = running.clone();
    other["sessionID"] = json!("pi:3f2a1b0c9d8e7f6a");
    assert!(parse_observation("gemini-web", &other).is_err());
}
