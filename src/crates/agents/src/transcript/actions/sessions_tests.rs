use super::super::{actions as all, result};
use serde_json::json;

const START: &str = "mcp__ccd_session__start_session";

#[test]
fn a_proposed_session_is_read_with_its_title_brief_and_initiation() {
    let brief = "很长的说明".repeat(100);
    let found = all(
        START,
        &json!({"initiation":"own_initiative","context":"fork","name":"start-hints","title":"开会话提示","prompt":brief}),
    );
    assert_eq!(found.len(), 1);
    let session = &found[0]["session"];
    assert_eq!(session["title"], "开会话提示");
    assert_eq!(session["initiation"], "own_initiative");
    let kept = session["brief"].as_str().unwrap();
    assert!(kept.len() <= super::BRIEF_BYTES && brief.starts_with(kept));
}

#[test]
fn a_proposal_started_or_withdrawn_is_read_by_its_id() {
    assert_eq!(
        all(START, &json!({"proposal_id":"task_4e8e4044"})),
        vec![json!({"session":{"start":"task_4e8e4044"}})]
    );
    assert_eq!(
        all(
            "mcp__ccd_session__dismiss_task",
            &json!({"task_id":"task_4e8e4044","reason":"stale"})
        ),
        vec![json!({"session":{"dismiss":"task_4e8e4044"}})]
    );
}

#[test]
fn agent_huds_own_start_session_is_not_the_apps() {
    let found = all(
        "mcp__agent-hud__start_session",
        &json!({"client":"claude","folder":"/tmp","text":"hi"}),
    );
    assert!(found.is_empty());
}

#[test]
fn the_apps_answers_are_read_into_the_result() {
    let proposed = "Proposed \"开会话提示\" (task_id: task_4e8e4044). The user sees a card and nothing runs until they start it.";
    assert_eq!(
        result(Some(proposed), false, false),
        json!({"failed":false,"outcome":"proposed","proposal":"task_4e8e4044"})
    );
    let started = "Started session \"Review\" (session_id: local_30bcabbd-57bf-43a6-9d7b-610aaaa09fc0, name: review-230). It runs on its own.";
    assert_eq!(
        result(Some(started), false, false),
        json!({"failed":false,"outcome":"started","session":"local_30bcabbd-57bf-43a6-9d7b-610aaaa09fc0"})
    );
    let chose = "The user chose \"New session\" — the session is already opening for \"清理\" (task_id: task_1ac94a0d). Write its brief now.";
    assert_eq!(result(Some(chose), false, false)["outcome"], "opening");
    let closed = "The user did not answer the card: they sent a new message instead. The offer is closed (task_id: task_9).";
    assert_eq!(result(Some(closed), false, false)["outcome"], "closed");
}

#[test]
fn a_start_refused_on_words_from_elsewhere_says_so() {
    let refused = "Start sessions only on the user's own words to you here; this turn runs an automated event, another session's message, or the task another session gave you.";
    let found = result(Some(refused), true, false);
    assert_eq!(found["failed"], true);
    assert_eq!(found["refusal"], "ownWords");
    assert!(found["output"]
        .as_str()
        .unwrap()
        .starts_with("Start sessions"));
}

#[test]
fn other_answers_and_command_output_are_left_alone() {
    let printed = "Proposed \"x\" (task_id: task_1)";
    assert!(result(Some(printed), false, true).get("outcome").is_none());
    assert_eq!(
        result(Some("The file was written"), false, false),
        json!({"failed":false})
    );
}
