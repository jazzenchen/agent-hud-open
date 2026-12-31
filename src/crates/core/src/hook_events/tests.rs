use super::*;
use crate::iso;
use serde_json::json;
use std::collections::HashSet;

fn observation(state: &str, at: i64) -> HookEvent {
    HookEvent {
        source: "pi".into(),
        session_id: "pi:session".into(),
        kind: "session-observation".into(),
        at_ms: at,
        data: json!({"state":state,"turnId":"turn","startedAtMs":at-1000,"outcome":null}),
    }
}

#[test]
fn a_cursor_prompt_makes_its_session_run_until_the_stop_hook() {
    let at = 1_792_470_000_000i64;
    let event = |kind: &str, at: i64, data: Value| HookEvent {
        source: "cursor".into(),
        session_id: "cursor:c1".into(),
        kind: kind.into(),
        at_ms: at,
        data,
    };
    let mut evidence = HookEvidence::default();
    assert!(evidence.ingest(
        &[event(
            "session-observation",
            at,
            json!({"state":"running","turnId":"g1","startedAtMs":at,"outcome":null}),
        )],
        at,
    ));
    let state = |evidence: &HookEvidence, now: i64| {
        let mut session =
            json!({"source":"cursor","id":"cursor:c1","state":"idle","updatedAt":iso(at - 60_000)});
        evidence.overlay(&mut session, now, None, None);
        session["state"].as_str().unwrap().to_owned()
    };
    assert_eq!(state(&evidence, at + 1_000), "running");
    // A prompt without a folder keeps the destination the log gave.
    let folder = json!({"kind":"cursor-agent","id":"c1","cwd":"/p"});
    let mut session = json!({"source":"cursor","id":"cursor:c1","state":"idle","updatedAt":iso(at - 60_000),"navigationTarget":folder});
    evidence.overlay(&mut session, at + 1_000, None, None);
    assert_eq!(session["navigationTarget"], folder);
    assert!(evidence.ingest(
        &[event("completion", at + 5_000, json!({"turnId":"g1"}))],
        at + 5_000,
    ));
    assert_eq!(state(&evidence, at + 6_000), "idle");
}

#[test]
fn a_qoder_stop_hook_still_completes_a_turn_recorded_by_a_runtime_segment() {
    let at = 1_792_470_000_000i64;
    let id = "11111111-1111-4111-8111-111111111111";
    let mut evidence = HookEvidence::default();
    assert!(evidence.ingest(
        &[HookEvent {
            source: "qoder".into(),
            session_id: id.into(),
            kind: "completion".into(),
            at_ms: at + 1_000,
            data: json!({"turnId":"stop-1","message":"Done"}),
        }],
        at + 1_100,
    ));
    let mut session = json!({
        "source":"qoder", "id":id, "state":"idle",
        "logPath":format!("/fixture/logs/sessions/project/{id}/segments/first.jsonl"),
        "liveFacts":{"turnStartedAt":iso(at),"lastEventAt":iso(at + 1_100)}
    });
    evidence.overlay(&mut session, at + 1_200, None, None);
    assert_eq!(session["liveFacts"]["outcome"], "completed");
    assert_eq!(session["liveFacts"]["turnId"], "stop-1");
    assert_eq!(session["liveFacts"]["message"], "Done");

    // A stale Stop cannot finish the next turn.
    session["state"] = json!("running");
    session["liveFacts"] = json!({"turnStartedAt":iso(at + 2_000),"lastEventAt":iso(at + 2_000)});
    evidence.overlay(&mut session, at + 2_100, None, None);
    assert_eq!(session["state"], "running");
    assert!(session["liveFacts"]["outcome"].is_null());
}

#[test]
fn a_stop_handoff_keeps_each_messages_answer_and_workspace() {
    let at = 1_792_470_000_000i64;
    let event = |kind: &str, at: i64, data: Value| HookEvent {
        source: "trae-cn".into(),
        session_id: "trae-cn:c1".into(),
        kind: kind.into(),
        at_ms: at,
        data,
    };
    let wake = event(
        "session-observation",
        at + 1_000,
        json!({"state":"running","turnId":"c1","startedAtMs":at+1_000,"workspace":"E:/project","prompt":"first words","delivered":"m-first","outcome":null}),
    );
    let stop_a = event(
        "completion",
        at + 2_000,
        json!({"turnId":"stop-a","message":"first answer","workspace":"E:/project"}),
    );
    let handoff = event(
        "session-observation",
        at + 2_001,
        json!({"state":"running","startedAtMs":at+2_001,"workspace":"E:/project","prompt":"second words","delivered":"m-second","outcome":null}),
    );
    let tool_b = event(
        "session-observation",
        at + 3_000,
        json!({"state":"running","turnId":"c1","startedAtMs":at+3_000,"outcome":null}),
    );
    let stop_b = event(
        "completion",
        at + 4_000,
        json!({"turnId":"stop-b","message":"second answer","workspace":"E:/project"}),
    );
    let row = |evidence: &HookEvidence, now: i64| {
        evidence
            .extra_sessions(now, 1, &HashSet::new())
            .into_iter()
            .find(|session| session["id"] == "trae-cn:c1")
            .unwrap()
    };
    let mut evidence = HookEvidence::default();
    evidence.ingest(
        &[
            wake.clone(),
            stop_a.clone(),
            handoff.clone(),
            tool_b.clone(),
        ],
        at + 3_500,
    );
    let while_b_runs = row(&evidence, at + 3_500);
    assert_eq!(while_b_runs["state"], "running");
    assert_eq!(while_b_runs["cwd"], "E:/project");
    assert_eq!(while_b_runs["liveFacts"]["prompt"], "second words");
    assert_eq!(while_b_runs["liveFacts"]["delivered"], "m-second");
    assert_eq!(
        while_b_runs["liveFacts"]["answers"]["m-first"]["message"],
        "first answer"
    );

    evidence.ingest(std::slice::from_ref(&stop_b), at + 4_500);
    let after_b_stops = row(&evidence, at + 4_500);
    assert_eq!(after_b_stops["state"], "idle");
    assert_eq!(after_b_stops["cwd"], "E:/project");
    assert_eq!(
        after_b_stops["liveFacts"]["answers"]["m-first"]["message"],
        "first answer"
    );
    assert_eq!(
        after_b_stops["liveFacts"]["answers"]["m-second"]["message"],
        "second answer"
    );
    assert_eq!(after_b_stops["liveFacts"]["message"], "second answer");
}

#[test]
fn a_new_prompt_or_duplicate_stop_cannot_inherit_or_overwrite_an_answer() {
    let at = 1_792_470_000_000i64;
    let event = |source: &str, kind: &str, at: i64, data: Value| HookEvent {
        source: source.into(),
        session_id: format!("{source}:c1"),
        kind: kind.into(),
        at_ms: at,
        data,
    };
    let mut evidence = HookEvidence::default();
    evidence.ingest(
        &[
            event("trae-cn", "session-observation", at + 1_000, json!({"state":"running","turnId":"c1","startedAtMs":at+1_000,"workspace":"E:/p","prompt":"first","delivered":"m-1","outcome":null})),
            event("trae-cn", "completion", at + 2_000, json!({"turnId":"stop-1","message":"original answer","workspace":"E:/p"})),
            event("trae-cn", "completion", at + 2_500, json!({"turnId":"stop-2","message":"duplicate changed","workspace":"E:/p"})),
            event("trae-cn", "session-observation", at + 3_000, json!({"state":"running","startedAtMs":at+3_000,"workspace":"E:/p","prompt":"second","delivered":"m-2","outcome":null})),
        ],
        at + 3_500,
    );
    let row = |evidence: &HookEvidence, now: i64| {
        evidence
            .extra_sessions(now, 1, &HashSet::new())
            .into_iter()
            .find(|session| session["id"] == "trae-cn:c1")
            .unwrap()
    };
    let running = row(&evidence, at + 3_500);
    assert_eq!(
        running["liveFacts"]["answers"]["m-1"]["message"],
        "original answer"
    );
    assert_eq!(
        running["liveFacts"]["answers"].as_object().unwrap().len(),
        1
    );

    // A user's own new prompt carries no delivered id; its Stop must not
    // inherit m-2 or overwrite m-1.
    evidence.ingest(
        &[
            event("trae-cn", "session-observation", at + 4_000, json!({"state":"running","turnId":"c1","startedAtMs":at+4_000,"workspace":"E:/p","prompt":"typed by user","outcome":null})),
            event("trae-cn", "completion", at + 5_000, json!({"turnId":"stop-3","message":"typed answer","workspace":"E:/p"})),
        ],
        at + 5_500,
    );
    let after = row(&evidence, at + 5_500);
    assert!(after["liveFacts"]["delivered"].is_null());
    assert_eq!(
        after["liveFacts"]["answers"]["m-1"]["message"],
        "original answer"
    );
    assert!(after["liveFacts"]["answers"].get("m-2").is_none());

    // Providers other than TRAE never get an archive exposed.
    let mut other = HookEvidence::default();
    other.ingest(
        &[
            event("cursor", "session-observation", at + 1_000, json!({"state":"running","turnId":"t1","startedAtMs":at+1_000,"workspace":"E:/p","prompt":"first","delivered":"m-c1","outcome":null})),
            event("cursor", "completion", at + 2_000, json!({"turnId":"t1","message":"cursor answer","workspace":"E:/p"})),
            event("cursor", "session-observation", at + 3_000, json!({"state":"running","turnId":"t2","startedAtMs":at+3_000,"workspace":"E:/p","prompt":"second","delivered":"m-c2","outcome":null})),
        ],
        at + 3_500,
    );
    let mut cursor = json!({"source":"cursor","id":"cursor:c1","state":"idle","updatedAt":iso(at),"liveFacts":{}});
    other.overlay(&mut cursor, at + 3_500, None, None);
    assert!(cursor["liveFacts"]["answers"].is_null());
}

#[test]
fn a_registered_idle_trae_session_is_materialized_without_a_fake_completion() {
    let at = 1_792_470_000_000i64;
    let mut evidence = HookEvidence::default();
    evidence.ingest(
        &[HookEvent {
            source: "trae-cn".into(),
            session_id: "trae-cn:new1".into(),
            kind: "session-observation".into(),
            at_ms: at,
            data: json!({"state":"idle","registered":true,"turnId":"new1","startedAtMs":at,"workspace":"E:/p","outcome":null}),
        }],
        at,
    );
    let rows = evidence.extra_sessions(at, 1, &HashSet::new());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], "trae-cn:new1");
    assert_eq!(rows[0]["state"], "idle");
    assert_eq!(rows[0]["cwd"], "E:/p");
    assert_eq!(rows[0]["liveFacts"]["turnId"], "new1");
    assert!(rows[0]["liveFacts"]["endedAt"].is_null());
    assert!(rows[0]["liveFacts"]["message"].is_null());
}

#[test]
fn a_turn_that_asked_for_the_user_waits_past_its_heartbeat() {
    let at = 1_792_470_000_000i64;
    let event = |kind: &str, at: i64, data: Value| HookEvent {
        source: "trae".into(),
        session_id: "trae:c1".into(),
        kind: kind.into(),
        at_ms: at,
        data,
    };
    let running = json!({"state":"running","turnId":"c1","startedAtMs":at,"outcome":null,"title":"Fix the login"});
    let mut evidence = HookEvidence::default();
    evidence.ingest(&[event("session-observation", at, running.clone())], at);
    let asked = at + 10_000;
    evidence.ingest(
        &[event(
            "attention",
            asked,
            json!({"message":"RunCommand needs your confirmation"}),
        )],
        asked,
    );
    let row = |evidence: &HookEvidence, now: i64| {
        evidence.extra_sessions(now, 1, &HashSet::new())[0].clone()
    };
    let waiting = row(&evidence, at + PI_HEARTBEAT + 60_000);
    assert_eq!(waiting["state"], "waiting");
    assert_eq!(waiting["title"], "Fix the login");
    assert_eq!(
        waiting["liveFacts"]["attention"]["message"],
        "RunCommand needs your confirmation"
    );
    // The answer runs the tool: the turn goes on.
    let answered = at + PI_HEARTBEAT + 90_000;
    evidence.ingest(&[event("session-observation", answered, running)], answered);
    assert_eq!(row(&evidence, answered + 1_000)["state"], "running");
    // Unanswered, it is quiet once the wait is over, and that is a change due.
    let mut evidence = HookEvidence::default();
    evidence.ingest(
        &[
            event(
                "session-observation",
                at,
                json!({"state":"running","turnId":"c1","startedAtMs":at,"outcome":null}),
            ),
            event("attention", asked, json!({"message":"Allow?"})),
        ],
        asked,
    );
    assert_eq!(
        evidence.next_change(at + PI_HEARTBEAT + 1),
        Some(asked + ASKED)
    );
    assert_eq!(row(&evidence, asked + ASKED)["state"], "idle");
}

#[test]
fn a_running_observation_falls_due_when_its_heartbeat_lapses() {
    let at = 1_792_470_000_000i64;
    let mut evidence = HookEvidence::default();
    evidence.ingest(&[observation("running", at)], at);
    let due = evidence.next_change(at + 1).unwrap();
    assert_eq!(due, at + PI_HEARTBEAT);
    assert_eq!(
        evidence.clock_fingerprint(due - 1),
        evidence.clock_fingerprint(at + 1)
    );
    assert_ne!(
        evidence.clock_fingerprint(due),
        evidence.clock_fingerprint(at + 1)
    );
}

#[test]
fn pi_heartbeat_expires_at_two_minutes_and_invalidates_session_revision() {
    let at = 1_792_470_000_000i64;
    let directory = tempfile::tempdir().unwrap();
    for state in ["running", "waiting"] {
        let mut core = crate::AgentHudCore::new(vec![], directory.path().join(state));
        core.hook_events.ingest(&[observation(state, at)], at);
        let before = core
            .hook_events
            .extra_sessions(at + PI_HEARTBEAT - 1, 1, &HashSet::new());
        assert_eq!(before[0]["state"], state);
        assert!(before[0]["liveFacts"]["endedAt"].is_null());
        core.refresh_sessions_revision(at + PI_HEARTBEAT - 1);
        let revision = core.sessions_revision;

        let after = core
            .hook_events
            .extra_sessions(at + PI_HEARTBEAT, 1, &HashSet::new());
        assert_eq!(after[0]["state"], "idle");
        assert_eq!(after[0]["liveFacts"]["endedAt"], iso(at));
        assert!(after[0]["liveFacts"]["outcome"].is_null());
        core.refresh_sessions_revision(at + PI_HEARTBEAT);
        assert_ne!(core.sessions_revision, revision);

        let renewed = at + PI_HEARTBEAT;
        core.hook_events
            .ingest(&[observation(state, renewed)], renewed);
        let rows = core.hook_events.extra_sessions(renewed, 1, &HashSet::new());
        assert_eq!(rows[0]["state"], state);
        assert!(rows[0]["liveFacts"]["endedAt"].is_null());
    }
}

#[test]
fn completed_observation_keeps_its_recorded_outcome_after_heartbeat_age() {
    let at = 1_792_470_000_000i64;
    let mut event = observation("completed", at);
    event.data["outcome"] = json!("completed");
    let mut evidence = HookEvidence::default();
    evidence.ingest(&[event], at);
    let rows = evidence.extra_sessions(at + PI_HEARTBEAT, 1, &HashSet::new());
    assert_eq!(rows[0]["state"], "idle");
    assert_eq!(rows[0]["liveFacts"]["outcome"], "completed");
    assert_eq!(rows[0]["liveFacts"]["endedAt"], iso(at));
}
