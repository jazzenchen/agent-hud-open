use super::*;

fn provider(status: &str, failure: Option<&str>) -> Value {
    json!({"id":"claude","name":"Claude Code","enabled":true,"accountStatus":{"status":status,"failure":failure,"notice":"Claude Code is signed out","failingSince":null}})
}
fn told(tracker: &mut Tracker, row: Value, now: i64) -> usize {
    tracker.update(&[], &[], &[], &[row], now)["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["kind"] == "sign-in-needed")
        .count()
}

#[test]
fn a_sign_out_is_told_once_a_day_and_again_after_signing_in() {
    let mut tracker = Tracker::new();
    let day = 86_400_000;
    let now = Utc::now().timestamp_millis();
    // The first look only notes how things stand.
    assert_eq!(told(&mut tracker, provider("ready", None), now), 0);
    let out = || provider("error", Some("signedOut"));
    assert_eq!(told(&mut tracker, out(), now + 1), 1);
    assert_eq!(told(&mut tracker, out(), now + 2), 1, "told once");
    // Signed in again, then out again within the day: told again.
    assert_eq!(told(&mut tracker, provider("ready", None), now + 3), 1);
    assert_eq!(told(&mut tracker, out(), now + 4), 2);
    let event = tracker.events.back().unwrap();
    assert_eq!(event["source"], "claude");
    assert_eq!(event["title"], "Claude Code");
    assert_eq!(event["message"], "Claude Code is signed out");
    assert_eq!(event["islandAlert"], true);
    // A failure that is not a sign-out in between does not count as
    // signing in, so the same day stays quiet.
    assert_eq!(
        told(&mut tracker, provider("error", Some("failed")), now + 5),
        2
    );
    assert_eq!(told(&mut tracker, out(), now + 6), 2);
    assert_eq!(told(&mut tracker, out(), now + day + 7), 2, "still out");
}

#[test]
fn a_reading_that_only_missed_an_answer_is_not_a_sign_out() {
    let mut tracker = Tracker::new();
    let now = Utc::now().timestamp_millis();
    assert_eq!(told(&mut tracker, provider("ready", None), now), 0);
    assert_eq!(
        told(&mut tracker, provider("error", Some("transient")), now + 1),
        0
    );
}

#[test]
fn a_subagent_completion_does_not_create_a_new_reply_alert() {
    let mut tracker = Tracker::new();
    let at = tracker.started + 30_000;
    let completed = |id: &str, parent: Option<&str>| {
        json!({
            "id": id,
            "source": "codex",
            "title": id,
            "model": "gpt-5.5",
            "parentId": parent,
            "liveFacts": {
                "outcome": "completed",
                "endedAt": iso(at),
                "turnId": "turn-1"
            }
        })
    };

    let events = tracker.update(
        &[completed("main", None), completed("child", Some("main"))],
        &[],
        &[],
        &[],
        at,
    );
    let completions = events["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["kind"] == "completion")
        .collect::<Vec<_>>();

    assert_eq!(completions.len(), 1);
    assert_eq!(completions[0]["sessionId"], "main");
}

fn codex(hooks: &[&str]) -> Value {
    json!({"id":"codex","name":"Codex","enabled":true,"accountStatus":{"status":"ready","unreviewedHooks":hooks}})
}
fn reviews(tracker: &mut Tracker, row: Value, now: i64) -> Vec<Value> {
    tracker.update(&[], &[], &[], &[row], now)["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["kind"] == "hooks-review-needed")
        .cloned()
        .collect()
}

#[test]
fn hooks_waiting_for_the_user_are_told_after_launch_then_once_a_day() {
    let mut tracker = Tracker::new();
    let day = 86_400_000;
    let start = tracker.started;
    let waiting = || codex(&["permissionRequest", "stop"]);
    // Right after launch the island would take it as already seen.
    assert!(reviews(&mut tracker, waiting(), start + 1_000).is_empty());
    let told = reviews(&mut tracker, waiting(), start + 30_000);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["source"], "codex");
    assert_eq!(told[0]["title"], "Codex");
    assert_eq!(told[0]["islandAlert"], true);
    assert_eq!(told[0]["hooks"], json!(["permissionRequest", "stop"]));
    assert!(told[0]["message"].as_str().unwrap().contains("Codex"));
    // Where to allow them, as Codex itself names it.
    let step = told[0]["step"].as_str().unwrap();
    assert!(step.contains("Review hooks") && step.contains("/hooks"));
    assert!(step.contains("Agent HUD") && !step.contains("Allow all"));
    assert_eq!(reviews(&mut tracker, waiting(), start + 60_000).len(), 1);
    assert_eq!(
        reviews(&mut tracker, waiting(), start + 30_000 + day).len(),
        2
    );
    // Allowed, then changed again: told at once.
    assert_eq!(
        reviews(&mut tracker, codex(&[]), start + 30_001 + day).len(),
        2
    );
    assert_eq!(
        reviews(&mut tracker, waiting(), start + 30_002 + day).len(),
        3
    );
}

#[test]
fn only_the_permission_hook_keeps_approvals_from_the_hud() {
    let mut tracker = Tracker::new();
    let at = tracker.started + 30_000;
    let approvals = reviews(&mut tracker, codex(&["permissionRequest"]), at);
    let mut tracker = Tracker::new();
    let at = tracker.started + 30_000;
    let progress = reviews(&mut tracker, codex(&["userPromptSubmit"]), at);
    assert_ne!(approvals[0]["message"], progress[0]["message"]);
}

#[test]
fn a_failed_or_limited_turn_and_a_closed_session_alert_but_an_interrupted_one_does_not() {
    let mut tracker = Tracker::new();
    let at = tracker.started + 30_000;
    let ended = |id: &str, outcome: &str, turn: Option<&str>| {
        json!({"id":id,"source":"claude","title":id,"parentId":null,
            "liveFacts":{"outcome":outcome,"endedAt":iso(at),"turnId":turn}})
    };
    let sessions = [
        ended("failed", "failed", Some("t1")),
        ended("limited", "limited", Some("t1")),
        ended("closed", "closed", None),
        ended("interrupted", "interrupted", Some("t1")),
        ended("no-turn", "completed", None),
    ];
    let outcomes = |events: Value| {
        let mut told = events["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["kind"] == "completion")
            .map(|event| {
                format!(
                    "{}:{}",
                    event["sessionId"].as_str().unwrap(),
                    event["outcome"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>();
        told.sort();
        told
    };
    assert_eq!(
        outcomes(tracker.update(&sessions, &[], &[], &[], at)),
        ["closed:closed", "failed:failed", "limited:limited"]
    );
    // Told once.
    assert_eq!(
        outcomes(tracker.update(&sessions, &[], &[], &[], at + 1)).len(),
        3
    );
}

fn subscribed() -> (Tracker, std::sync::mpsc::Receiver<StandardEvent>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut tracker = Tracker::new();
    tracker.standard = Some(std::sync::Arc::new(move |event| tx.send(event).unwrap()));
    (tracker, rx)
}

#[test]
fn standard_turns_share_the_hud_cutoff_and_dedup_but_keep_content_private() {
    let (mut tracker, rx) = subscribed();
    let at = tracker.started + 100;
    let mut row = json!({
        "source":"codex","id":"abc","client":"Codex CLI","title":"private title",
        "cwd":"/work","model":"gpt","logPath":"private path","tokens":500,
        "liveFacts":{"turnStartedAt":iso(at),"endedAt":iso(at+1),"outcome":"completed",
            "turnId":"t","message":"private reply"}
    });
    let mut old = row.clone();
    old["liveFacts"]["turnStartedAt"] = iso(at - 200);
    old["liveFacts"]["endedAt"] = iso(at - 100);
    tracker.update(&[old], &[], &[], &[], at);
    tracker.update(&[row.clone()], &[], &[], &[], at);
    let start = rx.try_recv().unwrap();
    assert_eq!(start.metadata()["type"], "session.turn.started");
    assert!(rx.try_recv().is_err());
    for _ in 0..2 {
        tracker.update(std::slice::from_ref(&row), &[], &[], &[], at + 1);
    }
    let done = rx.try_recv().unwrap();
    let m = done.metadata();
    assert_eq!(m["type"], "session.turn.completed");
    assert_eq!(m["version"], 1);
    assert_eq!(m["session_id"], "codex:abc");
    assert_eq!(m["native_session_id"], "abc");
    assert_eq!(m["agent"]["client"], "Codex CLI");
    assert_eq!(m["usage"], json!({"model":"gpt"}));
    assert_eq!(m["time"].as_str().unwrap().len(), 24);
    assert_ne!(m["event_id"], start.metadata()["event_id"]);
    assert!(!m.to_string().contains("private"));
    assert_eq!(done.with_content()["message"], "private reply");
    assert_eq!(tracker.events.len(), 1);
    assert!(rx.try_recv().is_err());

    row["liveFacts"]["outcome"] = json!("interrupted");
    row["liveFacts"]["turnId"] = json!("t2");
    row["liveFacts"]["turnStartedAt"] = Value::Null;
    tracker.update(&[row], &[], &[], &[], at + 2);
    let interrupted = rx.try_recv().unwrap();
    assert_eq!(interrupted.metadata()["type"], "session.turn.interrupted");
    assert_eq!(interrupted.metadata(), &interrupted.with_content());
    assert_eq!(tracker.events.len(), 1);
}

#[test]
fn standard_events_are_not_truncated_by_the_alert_history() {
    let (mut tracker, rx) = subscribed();
    let at = tracker.started + 1;
    let rows = (0..36)
        .map(|i| {
            json!({
                "source":"codebuddy","id":format!("codebuddy:{i}"),
                "liveFacts":{"outcome":(["failed","limited","closed"][i%3]),
                    "endedAt":iso(at+i as i64),"message":"detail","limitedUntil":iso(at+500)}
            })
        })
        .collect::<Vec<_>>();
    tracker.update(&rows, &[], &[], &[], at + 40);
    assert_eq!(tracker.events.len(), 32);
    let events = rx.try_iter().map(|e| e.with_content()).collect::<Vec<_>>();
    assert_eq!(events.len(), 36);
    assert_eq!(events[0]["session_id"], "codebuddy:0");
    assert_eq!(events[0]["native_session_id"], "0");
    assert_eq!(events[0]["error"], "detail");
    assert_eq!(events[1]["limited_until"], iso(at + 500));
    assert_eq!(events[2]["type"], "session.ended");
    assert_eq!(events[2]["reason"], "closed");
    assert!(events[2].get("turn_id").is_none());
}

#[test]
fn standard_quota_events_follow_crossings_and_resets() {
    let (mut tracker, rx) = subscribed();
    let now = tracker.started;
    for (offset, used) in [(0, 70), (1, 95), (2, 95), (3, 0)] {
        let quota = json!({"id":"q","vendor":"codex","usedPercent":used,
            "observedAt":iso(now+offset),"resetAt":iso(now+10000),"name":"private"});
        tracker.update(&[], &[quota], &[], &[], now + offset);
    }
    let events = rx.try_iter().map(|e| e.with_content()).collect::<Vec<_>>();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["type"], "quota.low");
    assert_eq!(events[0]["quota"]["used_percent"], 95.0);
    assert_eq!(events[1]["type"], "quota.reset");
    assert!(!events[0].to_string().contains("private"));
}

#[test]
fn standard_waiting_excludes_request_cards_and_compaction_requires_a_boundary() {
    let (mut tracker, rx) = subscribed();
    let t = tracker.started + 10;
    let mut row = json!({"id":"s","source":"codex","state":"waiting","liveFacts":{
        "activity":{"compactingSince":iso(t)},"attention":{"at":iso(t),"message":"private"},
        "requests":[{"kind":"permission"}]}});
    tracker.update(&[row.clone()], &[], &[], &[], t);
    assert!(rx.try_recv().is_err());
    row["liveFacts"]["requests"] = json!([]);
    row["liveFacts"]["attention"]["at"] = iso(t + 1);
    row["liveFacts"]["compactedAt"] = iso(t + 2);
    for _ in 0..2 {
        tracker.update(std::slice::from_ref(&row), &[], &[], &[], t + 2);
    }
    let waiting = rx.try_recv().unwrap();
    assert_eq!(waiting.metadata()["type"], "session.waiting");
    assert!(waiting.metadata().get("message").is_none());
    assert_eq!(waiting.with_content()["message"], "private");
    assert_eq!(
        rx.try_recv().unwrap().metadata()["type"],
        "session.context.compacted"
    );
    assert!(rx.try_recv().is_err());
    assert!(tracker.events.is_empty());
}

#[test]
fn standard_message_identity_survives_session_creation_and_protects_content() {
    use agent_hud_agents::{access::By, brand::Means};
    let event =
        |session, phase| StandardEvent::message("codex", session, "m-1", "r-1", By::Agent, phase);
    let sending = event(None, MessagePhase::Sending { text: "private" });
    assert!(sending.metadata().get("session_id").is_none());
    assert!(sending.metadata().get("text").is_none());
    assert!(sending.metadata().get("channel").is_none());
    assert_eq!(sending.with_content()["text"], "private");
    let done = event(
        Some("codex:s"),
        MessagePhase::Delivered {
            turn: Some("turn"),
            channel: Some(Means::Run),
        },
    );
    assert_eq!(
        done.metadata()["message_id"],
        sending.metadata()["message_id"]
    );
    assert_eq!(done.metadata()["request_id"], "r-1");
    assert_eq!(done.metadata()["session_id"], "codex:s");
    assert_eq!(done.metadata()["channel"], "run");
    assert_eq!(done.metadata()["turn_id"], "turn");
    assert_ne!(sending.metadata()["event_id"], done.metadata()["event_id"]);
    let failed = event(
        None,
        MessagePhase::Failed {
            code: "refused",
            channel: None,
        },
    );
    assert_eq!(failed.metadata()["code"], "refused");
    assert_eq!(failed.metadata(), &failed.with_content());
    assert!(failed.metadata().get("channel").is_none());
}

#[test]
fn repeated_session_actions_are_distinct_and_have_no_conversation_content() {
    let mut ids = std::collections::HashSet::new();
    for (action, kind) in [
        (SessionAction::TakenOver, "session.taken_over"),
        (SessionAction::Returned, "session.returned"),
        (SessionAction::TakenOver, "session.taken_over"),
        (SessionAction::Archived, "session.archived"),
    ] {
        let event = StandardEvent::session_action(action, "codex", "codex:abc");
        let data = event.metadata();
        assert_eq!(data["type"], kind);
        assert_eq!(
            StandardEvent::types().filter(|name| *name == kind).count(),
            1
        );
        assert_eq!(data["session_id"], "codex:abc");
        assert_eq!(data["native_session_id"], "abc");
        assert_eq!(&event.with_content(), data);
        assert!(ids.insert(data["event_id"].as_str().unwrap().to_string()));
    }
}

#[test]
fn gemini_task_permissions_notify_once_and_rearm_when_closed() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = AgentHudCore::new(vec![], dir.path().into());
    assert!(!core.gemini_task_permission(false));
    assert!(core.gemini_task_permission(true));
    assert!(!core.gemini_task_permission(true));
    let event = core.island_events.events.back().unwrap();
    assert_eq!(event["kind"], "task-permission");
    assert_eq!(event["islandAlert"], true);
    assert!(core.gemini_task_permission(false));
    assert!(core.island_events.events.is_empty());
    assert!(core.gemini_task_permission(true));
}
