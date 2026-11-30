use super::*;
use crate::transcript::at;
use serde_json::Value;
use std::path::PathBuf;

const SESSION: &str = "7fa736a2-34b0-4527-aac3-dca9ea46de80";
const TASK: &str = "native-test:bea7bd5d-aaaf-4af6-8608-f6ef4ba27237";
const OTHER: &str = "81725af4-ee5d-4744-ae65-965e2dc2a35a";
const STEM: &str = "0123456789abcdef0123456789abcdef01234567";

fn turn(phase: &str, sequence: u64, second: u64) -> Value {
    json!({
        "type": "runtime.turn", "phase": phase, "provider": "codex",
        "logicalSessionId": SESSION, "clientTaskId": TASK,
        "generation": 1, "sequence": sequence,
        "occurredAt": format!("2026-11-26T11:20:{second:02}Z")
    })
}

fn log() -> Log {
    Log::new(
        PathBuf::from(format!("{STEM}.jsonl.wiscode-visible.jsonl")),
        "wiscode",
    )
}

fn read(log: &mut Log, value: &Value) {
    ingest(log, &serde_json::to_vec(value).unwrap());
}

fn native_tokens(
    task: &str,
    sequence: u64,
    input: u64,
    output: u64,
    read: u64,
    write: u64,
) -> Value {
    json!({
        "type": "runtime.token", "provider": "codex", "logicalSessionId": SESSION,
        "generation": 1, "sequence": sequence, "occurredAt": "2026-11-26T11:20:41Z",
        "turnRef": {"logicalSessionId": SESSION, "generation": 1, "clientTaskId": task},
        "usage": {"inputTokens": input, "outputTokens": output, "cachedInputTokens": read,
                  "cacheCreationInputTokens": write, "totalTokens": input + output}
    })
}

#[test]
fn only_visible_lifecycle_journals_are_accepted() {
    assert!(accepts(&log().path));
    for suffix in [
        ".jsonl",
        ".jsonl.wiscode-conversation-state.json",
        ".jsonl.wiscode-visible.jsonl.bak",
    ] {
        assert!(!accepts(Path::new(&format!("{STEM}{suffix}"))));
    }
    assert!(!accepts(Path::new("other.jsonl.wiscode-visible.jsonl")));
}

#[test]
fn native_wiscode_turn_moves_from_running_to_completed() {
    let mut log = log();
    let start = turn("started", 5, 18);
    let done = turn("completed", 38, 42);
    read(&mut log, &start);
    assert_eq!(log.id, format!("wiscode:{SESSION}"));
    assert_eq!(log.client.as_deref(), Some("wiscode"));
    assert_eq!(
        log.live
            .session_state(at(&start["occurredAt"]).unwrap(), "wiscode", None),
        "running"
    );
    read(&mut log, &done);
    let now = at(&done["occurredAt"]).unwrap();
    assert_eq!(log.live.session_state(now, "wiscode", None), "idle");
    assert_eq!(
        log.live.facts(&log.id, "wiscode", now, None).unwrap()["outcome"],
        "completed"
    );
}

#[test]
fn a_late_or_foreign_terminal_does_not_close_a_running_turn() {
    let mut log = log();
    let start = turn("started", 5, 18);
    read(&mut log, &start);
    let mut wrong_task = turn("completed", 6, 23);
    wrong_task["clientTaskId"] = json!(OTHER);
    read(&mut log, &wrong_task);
    let mut wrong_session = turn("completed", 7, 25);
    wrong_session["logicalSessionId"] = json!(OTHER);
    read(&mut log, &wrong_session);
    let stale = turn("completed", 4, 17);
    read(&mut log, &stale);
    assert!(log.live.turns.back().unwrap().running);
    let done = turn("failed", 8, 42);
    read(&mut log, &done);
    assert_eq!(
        log.live.turns.back().unwrap().outcome.as_deref(),
        Some("failed")
    );
    read(&mut log, &turn("started", 9, 48));
    assert!(!log.live.turns.back().unwrap().running);
}

#[test]
fn wiscode_counts_latest_complete_turn_usage_once_without_counting_cached_input_twice() {
    let mut log = log();
    read(&mut log, &turn("started", 5, 18));
    read(&mut log, &native_tokens(TASK, 6, 60_000, 250, 30_000, 0));
    // The observed vendor journal maps the final report into the same turn.
    let final_usage = native_tokens(TASK, 7, 66_533, 273, 33_152, 0);
    read(&mut log, &final_usage);
    read(&mut log, &final_usage);
    assert!(!usage_observed(&log));
    assert_eq!(log.usage.total(), 0);
    let terminal = turn("completed", 8, 42);
    read(&mut log, &terminal);
    read(&mut log, &terminal);
    read(&mut log, &native_tokens(TASK, 9, 66_533, 273, 33_152, 0));
    assert_eq!(log.usage.input, 33_381);
    assert_eq!(log.usage.read, 33_152);
    assert_eq!(log.usage.output, 273);
    assert_eq!(log.usage.total(), 66_806);
    assert_eq!(log.meter_events.len(), 1);
    assert_eq!(log.meter_events.values().next().unwrap().model, "Unknown");
    assert!(usage_observed(&log));
}

#[test]
fn wiscode_requires_usage_and_context_to_match_the_current_turn() {
    let mut log = log();
    read(&mut log, &turn("started", 5, 18));
    read(&mut log, &native_tokens(OTHER, 6, 10, 2, 1, 0));
    read(&mut log, &native_tokens(TASK, 7, 10, 2, 8, 3));
    let mut missing = native_tokens(TASK, 8, 10, 2, 1, 0);
    missing["usage"]
        .as_object_mut()
        .unwrap()
        .remove("cacheCreationInputTokens");
    read(&mut log, &missing);

    let mut context = native_tokens(TASK, 9, 0, 0, 0, 0);
    context["type"] = json!("runtime.context_usage");
    context.as_object_mut().unwrap().remove("usage");
    context["contextUsage"] = json!({"used": 26_040, "total": 258_400});
    read(&mut log, &context);
    let terminal = turn("completed", 10, 42);
    read(&mut log, &terminal);
    assert_eq!(reported_context(&log), Some([26_040, 258_400]));
    assert!(!usage_observed(&log));
    assert!(log.meter_events.is_empty());
}
