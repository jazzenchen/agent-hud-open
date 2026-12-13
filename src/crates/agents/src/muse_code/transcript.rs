//! Muse Code's event-sourced `session.jsonl` reducer, and what its lines
//! show in a page of messages.
//!
//! One directory per session under the day it started
//! (`sessions/YYYY/MM/DD/<uuid>/session.jsonl`); a sub-agent's log sits in
//! `<uuid>/subagent/<child>/session.jsonl`. Each line is an envelope
//! (`{schema_version, id, stream, sequence, recorded_at, record_type,
//! payload_type, payload}`) with `recorded_at` in microseconds, except a
//! `retained_frame`, whose `children[].record_json` are whole records as
//! JSON strings. The conversation lives in `runtime.session` records whose
//! payload is a run event. The shapes are not Meta's documented contract;
//! they follow readers built against real sessions, and unknown records are
//! skipped, so a new event kind upstream must not break the session list.
mod items;

pub use items::ITEMS;

use crate::transcript::live::{last_paragraph, newer};
use crate::transcript::{n, text};
use crate::{Log, Usage};
use serde_json::{json, Value};
use std::path::Path;

/// The records one line holds: itself, or a retained frame's children.
pub(super) fn records(value: &Value) -> Vec<Value> {
    if value["payload_type"] == "retained_frame" || value["record_type"] == "retained_frame" {
        let children: Vec<Value> = value["children"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|child| {
                child["record_json"]
                    .as_str()
                    .and_then(|raw| serde_json::from_str(raw).ok())
                    .or_else(|| child.get("record").cloned())
            })
            .collect();
        if !children.is_empty() {
            return children;
        }
    }
    vec![value.clone()]
}

/// When a record was written, in milliseconds: `recorded_at` is
/// microseconds since the epoch.
pub(super) fn at(value: &Value) -> Option<i64> {
    value["recorded_at"]
        .as_i64()
        .filter(|at| *at > 0)
        .map(|at| at / 1000)
}

/// The run event a record carries, when it is one.
pub(super) fn event(value: &Value) -> Option<&Value> {
    let payload = &value["payload"];
    (value["payload_type"] == "runtime.session" && payload["kind"] == "run")
        .then(|| &payload["event"])
        .filter(|event| event.is_object())
}

/// A prompt as words: a string, or text parts.
pub(super) fn prompt_words(value: &Value) -> Option<String> {
    if let Some(words) = text(value) {
        return Some(words.to_owned());
    }
    let words = value
        .as_array()?
        .iter()
        .filter_map(|part| text(&part["text"]).or_else(|| text(part)))
        .collect::<Vec<_>>()
        .join("\n");
    (!words.trim().is_empty()).then_some(words)
}

impl Log {
    pub fn muse_code(&mut self, v: &Value) {
        for record in records(v) {
            self.muse_code_record(&record);
        }
    }

    fn muse_code_record(&mut self, v: &Value) {
        // The session is the stream's id; a sub-agent's log names its parent
        // by where it sits (`<parent>/subagent/<child>/session.jsonl`).
        let dir = self.path.parent().unwrap_or(Path::new("")).to_owned();
        let subagent = dir
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "subagent");
        let folder = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let own = text(&v["stream"]["id"]).unwrap_or(&folder).to_owned();
        if !own.is_empty() {
            self.own_id(&own);
        }
        self.live.is_subagent = subagent;
        if subagent {
            if let Some(parent) = dir
                .parent()
                .and_then(Path::parent)
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned())
            {
                self.live.parent_id = Some(format!("muse-code:{parent}"));
            }
        }
        let Some(at) = at(v) else {
            return;
        };
        self.clock(at);
        match v["payload_type"].as_str() {
            Some("runtime.session.metadata") => {
                if let Some(cwd) = text(&v["payload"]["workspace_root"]) {
                    self.cwd = Some(cwd.to_owned());
                }
            }
            Some("runtime.session.route_facts") => {
                if self.cwd.is_none() {
                    if let Some(cwd) = text(&v["payload"]["cwd"]) {
                        self.cwd = Some(cwd.to_owned());
                    }
                }
            }
            Some("session.workspace_branch.observed") => {
                if self.cwd.is_none() {
                    if let Some(cwd) = text(&v["payload"]["workspace_root"]) {
                        self.cwd = Some(cwd.to_owned());
                    }
                }
            }
            Some("session.name.changed") => {
                self.naming.name(0, text(&v["payload"]["new_name"]));
            }
            _ => {}
        }
        let Some(event) = event(v) else {
            return;
        };
        match event["kind"].as_str() {
            // A turn starts where its prompt is; a `started` with no prompt
            // (or an empty one) is not the person's turn.
            Some("started") => {
                let Some(prompt) = prompt_words(&event["prompt"]) else {
                    return;
                };
                let turn = turn_id(v, event);
                self.source_state["museTurn"] = json!(turn);
                if !self.live.is_subagent {
                    self.mark_prompt(Some(at), None);
                }
                newer(&mut self.live.last_message_at, at);
                self.title_from(&prompt);
                self.live.observe_source(&turn, true, Some(at), at, None);
            }
            Some("assistant_message_committed") => {
                if let Some(words) = prompt_words(&event["text"]) {
                    newer(&mut self.live.last_message_at, at);
                    if let Some(message) = last_paragraph(&words) {
                        if let Some(back) = self.live.turns.back_mut() {
                            back.message = Some(message);
                        }
                    }
                }
                self.touch_turn(at);
            }
            Some("model_completed") => {
                self.muse_code_usage(v, event, at);
                self.touch_turn(at);
            }
            Some("terminal") => {
                let turn = self.source_state["museTurn"]
                    .as_str()
                    .map(str::to_owned)
                    .or_else(|| self.live.turns.back().and_then(|turn| turn.id.clone()))
                    .unwrap_or_else(|| turn_id(v, event));
                let outcome = match text(&event["outcome"]).or_else(|| text(&event["status"])) {
                    Some("completed" | "complete" | "success") => Some("completed"),
                    Some("cancelled" | "canceled" | "interrupted" | "aborted") => {
                        Some("interrupted")
                    }
                    Some("failed" | "error") => Some("failed"),
                    _ => Some("completed"),
                };
                self.live.observe_source(&turn, false, None, at, outcome);
            }
            // The parent's copy of a sub-agent's usage duplicates the
            // sub-agent's own log, which is read as its own session.
            Some("workflow_child_lifecycle") => {}
            _ => self.touch_turn(at),
        }
    }

    fn touch_turn(&mut self, at: i64) {
        if let Some(turn) = self.source_state["museTurn"].as_str().map(str::to_owned) {
            self.live.touch_source(&turn, at);
        }
    }

    fn muse_code_usage(&mut self, v: &Value, event: &Value, at: i64) {
        let usage = &event["usage"];
        if !usage.is_object() {
            return;
        }
        let pick = |keys: &[&str]| keys.iter().map(|key| n(&usage[key])).max().unwrap_or(0);
        // OpenAI-subset semantics: cached tokens ride inside the input and
        // reasoning inside the output, so both are split out before counting.
        let cached = pick(&["cached_tokens", "cache_read_tokens", "cached_input_tokens"]);
        let reasoning = pick(&["reasoning_tokens", "reasoning"]);
        let input = pick(&["input_tokens", "inputTokens", "prompt_tokens"]);
        let output = pick(&["output_tokens", "outputTokens", "completion_tokens"]);
        let model = text(&event["model"])
            .or_else(|| text(&event["model_id"]))
            .or_else(|| text(&usage["model"]))
            .unwrap_or(&self.model)
            .to_owned();
        let duration_ms = ["duration_ms", "durationMs"]
            .iter()
            .map(|key| n(&event[key]))
            .find(|ms| *ms > 0);
        let key = text(&v["id"])
            .map(|id| format!("{}:{id}", self.id))
            .unwrap_or_else(|| format!("{}:o{}", self.id, self.meter_line_start));
        self.count_timed_source(
            key,
            &model,
            at,
            Usage {
                input: input.saturating_sub(cached),
                output: output.saturating_sub(reasoning),
                read: cached,
                write: pick(&["cache_write_tokens", "cache_creation_tokens"]),
                reasoning,
            },
            false,
            duration_ms,
        );
    }
}

/// A turn's id: the event's own where it names one, else the record that
/// started it, which the terminal record is matched back to through
/// `source_state`.
fn turn_id(v: &Value, event: &Value) -> String {
    text(&event["turn_id"])
        .or_else(|| text(&event["turnId"]))
        .or_else(|| text(&v["id"]))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("seq-{}", n(&v["sequence"])))
}

/// A turn starts at a `started` run event that carries a prompt.
pub static TURNS: crate::transcript::turns::Turns = crate::transcript::turns::Turns {
    start: |value| {
        records(value).into_iter().find_map(|record| {
            let event = event(&record)?;
            (event["kind"] == "started" && prompt_words(&event["prompt"]).is_some()).then(|| {
                crate::transcript::turns::TurnStart::whole(
                    Some(turn_id(&record, event)),
                    at(&record)
                        .map(|at| json!(crate::iso(at).unwrap_or_default()))
                        .as_ref(),
                )
            })
        })
    },
    may_name: |line| crate::transcript::turns::has(line, b"started"),
};

#[cfg(test)]
mod tests {
    use crate::Log;
    use serde_json::Value;

    const T0: i64 = 1_792_470_000_000;

    fn lines() -> Vec<Value> {
        include_str!("../../tests/fixtures/muse-code/macos/session.jsonl")
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn log(path: &str, count: usize) -> Log {
        let mut log = Log::new(path.into(), "muse-code");
        for line in &lines()[..count] {
            log.parse(line);
        }
        log
    }

    #[test]
    fn a_session_is_read_from_its_envelopes() {
        let log = log(
            "sessions/2026/12/12/11111111-2222-3333-4444-555555555555/session.jsonl",
            9,
        );
        assert_eq!(log.id, "muse-code:11111111-2222-3333-4444-555555555555");
        assert_eq!(log.cwd.as_deref(), Some("/w/app"));
        // The retained frame's rename titles it over its first prompt.
        assert_eq!(log.title(), "Login form fix");
        assert_eq!(log.model, "muse-spark-1.3");
        // Cached and reasoning are split out of the input and output; the
        // workflow child's copy of a sub-agent's usage is not counted.
        assert_eq!(log.usage.input, 600);
        assert_eq!(log.usage.read, 400);
        assert_eq!(log.usage.output, 180);
        assert_eq!(log.usage.reasoning, 120);
        assert_eq!(log.meter_events.len(), 1);
        assert_eq!(
            log.live.session_state(T0 + 20_000, "muse-code", None),
            "idle"
        );
        let turn = log.live.turns.back().unwrap();
        assert_eq!(turn.started, Some(T0 + 1_000));
        assert_eq!(turn.outcome.as_deref(), Some("completed"));
        assert_eq!(turn.message.as_deref(), Some("The login form is fixed."));
    }

    #[test]
    fn a_running_turn_and_its_rows() {
        let log = log(
            "sessions/2026/12/12/11111111-2222-3333-4444-555555555555/session.jsonl",
            4,
        );
        assert_eq!(
            log.live.session_state(T0 + 4_000, "muse-code", None),
            "running"
        );
        let rows: Vec<_> = lines()
            .iter()
            .enumerate()
            .flat_map(|(offset, line)| (super::ITEMS.read)(line, offset as u64))
            .map(|item| {
                (
                    item.role.as_str().to_owned(),
                    item.is_prompt,
                    item.text.unwrap_or_default(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("user".into(), true, "fix the login form".into()),
                ("assistant".into(), false, String::new()),
                ("tool".into(), false, "file.txt".into()),
                (
                    "assistant".into(),
                    false,
                    "Done.\n\nThe login form is fixed.".into()
                ),
            ]
        );
    }

    #[test]
    fn a_sub_agents_log_names_its_parent() {
        let log = log(
            "sessions/2026/12/12/parent-uuid/subagent/child-uuid/session.jsonl",
            2,
        );
        assert!(log.live.is_subagent);
        assert_eq!(log.live.parent_id.as_deref(), Some("muse-code:parent-uuid"));
    }

    #[test]
    fn a_started_event_without_a_prompt_starts_no_turn() {
        let mut log = Log::new("sessions/2026/12/12/x/session.jsonl".into(), "muse-code");
        log.parse(&serde_json::json!({"id":"r1","stream":{"id":"x"},"recorded_at":1792470000000000i64,"payload_type":"runtime.session","payload":{"kind":"run","event":{"kind":"started","prompt":""}}}));
        assert!(log.live.turns.is_empty());
        assert_eq!(log.id, "muse-code:x");
    }
}
