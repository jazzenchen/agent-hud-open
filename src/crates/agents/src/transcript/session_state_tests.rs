use crate::transcript::Log;
use chrono::{DateTime, Utc};
use serde_json::json;

fn iso(at: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(at)
        .unwrap()
        .to_rfc3339()
}

/// The state holds until `next_change` and moves then.
fn moves_at_next_change(log: &Log, now: i64) -> i64 {
    let next = log
        .live
        .next_change(now, "claude", None)
        .expect("a change falls due");
    let state = log.live.session_state(now, "claude", None);
    assert_eq!(log.live.session_state(next - 1, "claude", None), state);
    assert_ne!(log.live.session_state(next, "claude", None), state);
    next
}

#[test]
fn a_running_turn_changes_when_it_is_abandoned() {
    let now = Utc::now().timestamp_millis();
    let mut log = Log::new("/tmp/next-change.jsonl".into(), "claude");
    log.parse(&json!({"type":"user","sessionId":"s","timestamp":iso(now - 100_000),"uuid":"u1","message":{"role":"user","content":"Fix the build"}}));
    log.parse(&json!({"type":"assistant","sessionId":"s","timestamp":iso(now - 90_000),"message":{"id":"m1","model":"claude-opus-4-5","role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}],"usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    assert_eq!(log.live.session_state(now, "claude", None), "running");
    let last = log.live.last_event().unwrap();
    assert_eq!(moves_at_next_change(&log, now), last + super::ABANDONED_MS);
}

#[test]
fn a_finished_turn_has_no_change_due() {
    let now = Utc::now().timestamp_millis();
    let mut log = Log::new("/tmp/next-change-done.jsonl".into(), "claude");
    log.parse(&json!({"type":"user","sessionId":"s","timestamp":iso(now - 100_000),"uuid":"u1","message":{"role":"user","content":"Fix the build"}}));
    log.parse(&json!({"type":"assistant","sessionId":"s","timestamp":iso(now - 90_000),"message":{"id":"m1","model":"claude-opus-4-5","role":"assistant","content":[{"type":"text","text":"Done."}],"stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    let state = log.live.session_state(now, "claude", None);
    match log.live.next_change(now, "claude", None) {
        Some(next) => {
            assert_eq!(log.live.session_state(next - 1, "claude", None), state);
            assert_ne!(log.live.session_state(next, "claude", None), state);
        }
        None => assert_eq!(
            log.live.session_state(now + 3_600_000, "claude", None),
            state
        ),
    }
}

#[test]
fn a_claude_session_s_last_message_is_its_last_prompt_or_words() {
    let now = Utc::now().timestamp_millis();
    let mut log = Log::new("/tmp/last-message-claude.jsonl".into(), "claude");
    log.parse(&json!({"type":"user","sessionId":"s","timestamp":iso(now - 100_000),"uuid":"u1","message":{"role":"user","content":"Fix the build"}}));
    assert_eq!(log.live.last_message_at, Some(now - 100_000));
    log.parse(&json!({"type":"assistant","sessionId":"s","timestamp":iso(now - 90_000),"message":{"id":"m1","model":"claude-opus-4-5","role":"assistant","content":[{"type":"text","text":"Looking."},{"type":"tool_use","id":"t1","name":"Bash","input":{}}],"usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    assert_eq!(log.live.last_message_at, Some(now - 90_000));
    // A tool call, its result and the stop hook's line are no message.
    log.parse(&json!({"type":"assistant","sessionId":"s","timestamp":iso(now - 80_000),"message":{"id":"m2","model":"claude-opus-4-5","role":"assistant","content":[{"type":"tool_use","id":"t2","name":"Bash","input":{}}],"usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    log.parse(&json!({"type":"user","sessionId":"s","timestamp":iso(now - 70_000),"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t2","content":"ok"}]}}));
    log.parse(&json!({"type":"system","subtype":"stop_hook_summary","sessionId":"s","timestamp":iso(now - 60_000)}));
    assert_eq!(log.live.last_message_at, Some(now - 90_000));
    assert_eq!(log.live.last_event(), Some(now - 60_000));
}

#[test]
fn a_codex_session_s_last_message_is_its_last_prompt_or_words() {
    let now = Utc::now().timestamp_millis();
    let mut log = Log::new("/tmp/last-message-codex.jsonl".into(), "codex");
    log.parse(&json!({"type":"event_msg","timestamp":iso(now - 100_000),"payload":{"type":"task_started","turn_id":"t1"}}));
    log.parse(&json!({"type":"event_msg","timestamp":iso(now - 99_000),"payload":{"type":"user_message","message":"Fix the build"}}));
    assert_eq!(log.live.last_message_at, Some(now - 99_000));
    log.parse(&json!({"type":"event_msg","timestamp":iso(now - 90_000),"payload":{"type":"agent_message","message":"Looking."}}));
    log.parse(&json!({"type":"response_item","timestamp":iso(now - 80_000),"payload":{"type":"function_call","name":"shell","call_id":"c1"}}));
    log.parse(&json!({"type":"event_msg","timestamp":iso(now - 70_000),"payload":{"type":"task_complete","turn_id":"t1"}}));
    assert_eq!(log.live.last_message_at, Some(now - 90_000));
}

#[test]
fn anomalous_future_timestamps_do_not_pin_running_or_schedule_future_wakeups() {
    let now = Utc::now().timestamp_millis();
    let future = now + 365 * 86_400_000;
    let mut corrupted = Log::new(std::env::temp_dir().join("future-turn.jsonl"), "claude");
    corrupted.parse(&json!({"type":"user","sessionId":"s-future","timestamp":iso(future),"uuid":"u1","message":{"role":"user","content":"Future skew"}}));
    corrupted.parse(&json!({"type":"assistant","sessionId":"s-future","timestamp":iso(future + 1_000),"message":{"id":"m1","model":"claude-opus-4-5","role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}],"usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    assert_eq!(corrupted.live.session_state(now, "claude", None), "idle");
    assert_eq!(corrupted.live.next_change(now, "claude", None), None);

    // Small clock skew (5 s ahead) and the exact +60 s boundary still count as in flight,
    // while +60.001 s does not.
    let skew = now + 5_000;
    let mut jitter = Log::new(std::env::temp_dir().join("jitter-turn.jsonl"), "claude");
    jitter.parse(&json!({"type":"user","sessionId":"s-jitter","timestamp":iso(skew),"uuid":"u2","message":{"role":"user","content":"Slight clock drift"}}));
    assert_eq!(jitter.live.session_state(now, "claude", None), "running");
    assert_eq!(
        jitter.live.next_change(now, "claude", None),
        Some(skew + super::ABANDONED_MS)
    );

    let edge_ok = now + super::MAX_FUTURE_SKEW_MS;
    let mut at_limit = Log::new(std::env::temp_dir().join("edge-ok.jsonl"), "claude");
    at_limit.parse(&json!({"type":"user","sessionId":"s-edge-ok","timestamp":iso(edge_ok),"uuid":"u3","message":{"role":"user","content":"At 60s skew"}}));
    assert_eq!(at_limit.live.session_state(now, "claude", None), "running");

    let edge_over = now + super::MAX_FUTURE_SKEW_MS + 1;
    let mut over_limit = Log::new(std::env::temp_dir().join("edge-over.jsonl"), "claude");
    over_limit.parse(&json!({"type":"user","sessionId":"s-edge-over","timestamp":iso(edge_over),"uuid":"u4","message":{"role":"user","content":"Past 60s skew"}}));
    assert_eq!(over_limit.live.session_state(now, "claude", None), "idle");

    // Valid current activity + ordinary non-terminal anomalous future events (both system
    // progress/command lines and in-flight tool_use lines) must neither prematurely end
    // the live turn nor pin it in "running" until the future date.
    let mut mixed = Log::new(std::env::temp_dir().join("mixed-turn.jsonl"), "claude");
    mixed.parse(&json!({"type":"user","sessionId":"s-mixed","timestamp":iso(now - 60_000),"uuid":"u5","message":{"role":"user","content":"Real prompt"}}));
    mixed.parse(&json!({"type":"assistant","sessionId":"s-mixed","timestamp":iso(now - 50_000),"message":{"id":"m5","model":"claude-opus-4-5","role":"assistant","content":[{"type":"text","text":"Working..."}],"usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    mixed.parse(&json!({"type":"system","subtype":"local_command","sessionId":"s-mixed","timestamp":iso(future)}));
    assert_eq!(mixed.live.plausible_last_event(now), Some(now - 50_000));
    assert_eq!(mixed.live.session_state(now, "claude", None), "running");
    assert_eq!(
        mixed.live.next_change(now, "claude", None),
        Some(now - 50_000 + super::ABANDONED_MS)
    );
    assert_eq!(
        mixed
            .live
            .session_state(now - 50_000 + super::ABANDONED_MS, "claude", None),
        "idle"
    );

    mixed.parse(&json!({"type":"assistant","sessionId":"s-mixed","timestamp":iso(future),"message":{"id":"m6","model":"claude-opus-4-5","role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}],"usage":{"input_tokens":4,"output_tokens":2,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    assert_eq!(mixed.live.plausible_last_event(now), Some(now - 50_000));
    assert_eq!(mixed.live.session_state(now, "claude", None), "running");
    assert_eq!(
        mixed.live.next_change(now, "claude", None),
        Some(now - 50_000 + super::ABANDONED_MS)
    );

    // A real terminal event after a future-skewed non-terminal line (at real clock time),
    // and a real terminal event carrying a future timestamp itself, must both settle to "idle".
    let mut future_stopped = mixed.clone();
    future_stopped.parse(&json!({"type":"system","subtype":"stop_hook_summary","sessionId":"s-mixed","timestamp":iso(future + 2_000)}));
    assert_eq!(
        future_stopped.live.session_state(now, "claude", None),
        "idle"
    );
    assert_eq!(future_stopped.live.next_change(now, "claude", None), None);
    assert_eq!(
        future_stopped.live.plausible_last_event(now),
        Some(now - 50_000)
    );

    let mut real_end_turn = mixed.clone();
    real_end_turn.parse(&json!({"type":"assistant","sessionId":"s-mixed","timestamp":iso(now - 42_000),"message":{"id":"m7","model":"claude-opus-4-5","role":"assistant","content":[{"type":"text","text":"All done."}],"stop_reason":"end_turn","usage":{"input_tokens":4,"output_tokens":3,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    assert_eq!(
        real_end_turn.live.session_state(now, "claude", None),
        "idle"
    );
    assert_eq!(real_end_turn.live.next_change(now, "claude", None), None);

    // Real terminal rate-limit completion at normal clock time + legitimate future `limited_until`.
    let reset_until = now + 7_200_000;
    mixed
        .live
        .terminal(None, now - 40_000, Some("rate_limited"), Some(reset_until));
    assert_eq!(mixed.live.session_state(now, "claude", None), "idle");
    assert_eq!(mixed.live.next_change(now, "claude", None), None);
    let facts = mixed
        .live
        .facts("s-mixed", "claude", now, None)
        .expect("facts emitted");
    assert_eq!(
        facts["limitedUntil"].as_str(),
        Some(iso(reset_until).as_str())
    );
}

#[test]
fn late_terminal_older_than_normal_activity_is_rejected_while_future_skew_does_not_block_completion(
) {
    let now = Utc::now().timestamp_millis();
    let future = now + 365 * 86_400_000;

    // 1. Baseline ordering semantics: normal start (T-60s) -> newer normal activity (T-20s)
    // -> late-arriving older terminal events (T-40s, still >= start) MUST be rejected and
    // leave the turn "running".
    let mut normal = Log::new(
        std::env::temp_dir().join("normal-late-stop.jsonl"),
        "claude",
    );
    normal.parse(&json!({"type":"user","sessionId":"s-order","timestamp":iso(now - 60_000),"uuid":"u1","message":{"role":"user","content":"Start work"}}));
    normal.parse(&json!({"type":"assistant","sessionId":"s-order","timestamp":iso(now - 20_000),"message":{"id":"m1","model":"claude-opus-4-5","role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}],"usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));

    let mut late_stop_hook = normal.clone();
    late_stop_hook.parse(&json!({"type":"system","subtype":"stop_hook_summary","sessionId":"s-order","timestamp":iso(now - 40_000)}));
    assert_eq!(
        late_stop_hook.live.session_state(now, "claude", None),
        "running",
        "stop_hook_summary older than already-observed normal activity must be rejected"
    );

    let mut late_generic_terminal = normal.clone();
    late_generic_terminal
        .live
        .terminal(None, now - 40_000, Some("completed"), None);
    assert_eq!(
        late_generic_terminal
            .live
            .session_state(now, "claude", None),
        "running",
        "terminal(None) older than already-observed normal activity must be rejected"
    );

    // 2. Anomalous future non-terminal activity (T+365d) after normal activity (T-20s):
    // a stale terminal older than T-20s (at T-40s) is STILL rejected, whereas a genuine
    // completion at T-10s (>= T-20s) closes the turn to "idle".
    normal.parse(&json!({"type":"assistant","sessionId":"s-order","timestamp":iso(future),"message":{"id":"m2","model":"claude-opus-4-5","role":"assistant","content":[{"type":"tool_use","id":"t2","name":"Read","input":{}}],"usage":{"input_tokens":6,"output_tokens":3,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}));
    normal.parse(&json!({"type":"system","subtype":"stop_hook_summary","sessionId":"s-order","timestamp":iso(now - 40_000)}));
    assert_eq!(
        normal.live.session_state(now, "claude", None),
        "running",
        "even after future skew, a stop event older than real observed activity (T-20s) is rejected"
    );

    normal.parse(&json!({"type":"system","subtype":"stop_hook_summary","sessionId":"s-order","timestamp":iso(now - 10_000)}));
    assert_eq!(
        normal.live.session_state(now, "claude", None),
        "idle",
        "a real stop event newer than real observed activity (T-10s >= T-20s) closes the turn despite future skew"
    );
}

#[test]
fn extreme_call_and_session_timestamps_do_not_overflow_signed_subtraction() {
    use crate::transcript::call_timing::{CallTiming, RecentCall};
    let call = RecentCall {
        id: "c1".into(),
        at: -10,
        model: "claude-opus-4-5".into(),
        tools: Vec::new(),
        started: Some(i64::MAX),
        ended: Some(-10),
    };
    assert_eq!(call.took(), None);

    let timing = CallTiming {
        request_at: [Some(i64::MAX), None],
        replies: Vec::new(),
    };
    assert_eq!(timing.since_request(0, -10), None);
}
