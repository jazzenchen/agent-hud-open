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

fn thread(source: &str, id: &str, name: &str, child: Option<&str>, at: i64) -> HookEvent {
    agent_hud_agents::parse_event(source,"--session-origin-hook",&json!({"session_id":id,"hook_event_name":name,"agent_id":child,"agent_type":"Explore","turn_id":"one"}),at).unwrap().unwrap()
}

#[test]
fn a_completed_answer_with_a_next_step_is_not_a_running_or_blocked_hook() {
    let mut evidence = HookEvidence::default();
    let at = 1_792_470_000_000;
    let mut rows = [
        json!({"source":"claude","id":"s","state":"waiting","liveFacts":{"outcome":"completed","endedAt":iso(at+1)}}),
    ];
    let requests = crate::requests::Requests::default();
    let _card=requests.register_native("suggestion".into(),json!({"source":"claude","sessionId":"s","kind":"question","toolName":"mcp__ccd_turn__wrap_up"}),at).unwrap();
    let start = thread("claude", "s", "UserPromptSubmit", None, at);
    evidence.ingest(&[start], at);
    evidence.mark_activity(
        &mut rows,
        at + 2,
        requests.held_hooks(),
        &Default::default(),
    );
    assert!(rows[0]["hookActivity"].is_null());
    assert_eq!(requests.views(at + 2).len(), 1);
}

#[test]
fn hook_badges_follow_the_turn_and_not_a_stale_or_async_question() {
    let at = 1_792_470_000_000;
    for (source, end) in [
        ("codex", "Stop"),
        ("codex", "Interrupt"),
        ("claude", "StopFailure"),
        ("claude", "SessionEnd"),
    ] {
        let mut evidence = HookEvidence::default();
        let badge = |e: &HookEvidence, now| {
            let mut rows = [
                json!({"source":source,"id":"s","state":"waiting","liveFacts":{"requests":[{"isBlocking":false}]}}),
            ];
            e.mark_activity(&mut rows, now, HashSet::new(), &Default::default());
            rows[0]["hookActivity"]["state"].clone()
        };
        evidence.ingest(&[thread(source, "s", "SessionStart", None, at)], at);
        assert!(badge(&evidence, at).is_null());
        evidence.ingest(
            &[thread(source, "s", "UserPromptSubmit", None, at + 1)],
            at + 1,
        );
        assert_eq!(badge(&evidence, at + 2), "running");
        assert!(badge(&evidence, at + 1 + ASKED).is_null());
        evidence.ingest(&[thread(source, "s", end, None, at + 3)], at + 3);
        assert!(badge(&evidence, at + 4).is_null());
    }
}

#[test]
fn a_grandchild_and_a_blocked_sibling_belong_to_one_root() {
    let at = 1_792_470_000_000;
    let mut e = HookEvidence::default();
    let mut rows = [
        json!({"source":"codex","id":"root","state":"idle"}),
        json!({"source":"codex","id":"mid","parentId":"root"}),
        json!({"source":"codex","id":"leaf","title":"Tests","parentId":"mid"}),
    ];
    e.ingest(
        &[
            thread("codex", "root", "UserPromptSubmit", None, at),
            thread("codex", "root", "Stop", None, at + 1),
            thread("codex", "mid", "SubagentStart", Some("leaf"), at),
            thread("codex", "root", "SubagentStart", Some("other"), at),
        ],
        at + 1,
    );
    let requests = crate::requests::Requests::default();
    let ticket=requests.register(agent_hud_agents::parse_request("codex",&json!({"session_id":"root","agent_id":"other","tool_name":"Bash","tool_input":{"command":"pwd"}})).unwrap().unwrap(),at);
    e.mark_activity(
        &mut rows,
        at + 2,
        requests.held_hooks(),
        &Default::default(),
    );
    assert!(rows[0]["hookActivity"]["state"].is_null());
    let children = &rows[0]["hookActivity"]["children"];
    assert_eq!(children.as_array().unwrap().len(), 2);
    assert_eq!(children[0]["name"], "Tests");
    assert_eq!(children[0]["state"], "running");
    assert_eq!(children[1]["state"], "waiting");
    assert!(rows[1]["hookActivity"].is_null() && rows[2]["hookActivity"].is_null());
    requests.cancel(&ticket.id);
    e.ingest(
        &[
            thread("codex", "mid", "SubagentStop", Some("leaf"), at + 3),
            thread("codex", "root", "SubagentStop", Some("other"), at + 3),
        ],
        at + 3,
    );
    let mut next = rows.map(|mut r| {
        r.as_object_mut().unwrap().remove("hookActivity");
        r
    });
    e.mark_activity(
        &mut next,
        at + 4,
        requests.held_hooks(),
        &Default::default(),
    );
    assert!(next[0]["hookActivity"].is_null());
}
