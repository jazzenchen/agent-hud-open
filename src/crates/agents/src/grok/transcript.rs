//! Grok CLI JSONL session reducer (`updates.jsonl`).
//! Multi-session inference records from `unified.jsonl` are mapped onto the same session.
use crate::transcript::{
    at,
    items::{Items, Line, LineItem, LineKind, ToolCall},
    live::{Activity, Call, Work},
    n, native, text,
    turns::{TurnStart, Turns},
};
use crate::{Log, Usage};
use serde_json::{json, Value};

fn timestamp(v: &Value) -> Option<i64> {
    at(&v["params"]["_meta"]["agentTimestampMs"])
        .or_else(|| v["timestamp_us"].as_i64().map(|t| t / 1_000))
        .or_else(|| v["timestamp"].as_i64()?.checked_mul(1_000))
}

// A resumed CLI process restarts its event counter. Two writers can
// append different messages with the same eventId to this file.
fn event_id(v: &Value) -> Option<String> {
    let id = text(&v["params"]["_meta"]["eventId"])?;
    Some(match v["timestamp_us"].as_i64() {
        Some(written) => format!("{id}@{written}"),
        None => id.to_owned(),
    })
}

fn update(v: &Value) -> Option<&Value> {
    matches!(
        v["method"].as_str(),
        Some("session/update" | "_x.ai/session/update")
    )
    .then_some(&v["params"]["update"])
}

// A follow-up submitted as the result of Stop is logged only in the
// outcome of Agent HUD's own callback.
fn feedback(u: &Value) -> Option<&str> {
    if u["sessionUpdate"] != "hook_execution" || u["event_name"] != "stop" {
        return None;
    }
    u["runs"].as_array()?.iter().find_map(|r| {
        let status = &r["status"];
        if !text(&r["name"])?.starts_with("global/agent-hud:stop[") || status["blocked"] != true {
            return None;
        }
        text(&status["error"])?.strip_prefix("blocked stop: ")
    })
}

// Pictures and interjections are part of the turn already in progress.
// An interjection also carries model-facing instructions around displayText.
fn prompt(u: &Value) -> bool {
    u["sessionUpdate"] == "user_message_chunk"
        && u["_meta"]["interjection"] != true
        && u["content"]["type"] != "image"
}

pub static TURNS: Turns = Turns {
    start: |v| {
        let u = update(v)?;
        if !prompt(u) && feedback(u).is_none() {
            return None;
        }
        let meta = &v["params"]["_meta"];
        Some(TurnStart {
            turn: text(&meta["promptId"])
                .map(str::to_owned)
                .or_else(|| event_id(v)),
            started: timestamp(v).map(Value::from),
            whole: true,
        })
    },
    may_name: |line| {
        crate::transcript::turns::has(line, b"user_message_chunk")
            || crate::transcript::turns::has(line, b"blocked stop: ")
    },
};
fn outcome(update: &Value) -> Option<&'static str> {
    match update["stop_reason"].as_str()? {
        "end_turn" => Some("completed"),
        "cancelled" | "interrupted" => Some("interrupted"),
        _ => None,
    }
}

pub static ITEMS: Items = Items {
    native: native::Provider {
        ended: |v| {
            let u = update(v)?;
            if u["sessionUpdate"] != "turn_completed" {
                return None;
            }
            // Like the live reader, close the current turn. The completion's
            // prompt_id can differ from the eventId used by the transcript.
            Some(native::End {
                turn: text(&v["params"]["_meta"]["promptId"]),
                outcome: outcome(u)?,
                at_ms: timestamp(v),
            })
        },
        ..native::LINES
    },
    read: |v, offset| item(v, offset).into_iter().collect(),
};

fn item(v: &Value, offset: u64) -> Option<LineItem> {
    let u = update(v)?;
    let kind = u["sessionUpdate"].as_str()?;
    let id = event_id(v).unwrap_or_else(|| format!("o{offset}"));
    let line = Line {
        parent: None,
        timestamp: timestamp(v).and_then(crate::iso),
        // Interjections are user messages even though they do not start a turn.
        prompt: (kind == "user_message_chunk" && u["content"]["type"] == "text")
            || feedback(u).is_some(),
        origin: None,
    };
    let call = &u["toolCallId"];
    match kind {
        "hook_execution" => Some(line.item(id, "user", json!(feedback(u)?), None, &Value::Null)),
        "user_message_chunk" | "agent_message_chunk" | "agent_thought_chunk" => {
            let content = &u["content"];
            let words = match content["type"].as_str()? {
                "text" if kind == "user_message_chunk" => {
                    text(&content["_meta"]["displayText"]).unwrap_or(content["text"].as_str()?)
                }
                "text" => content["text"].as_str()?,
                "image" => "[Image]",
                _ => return None,
            };
            let mut row = line.item(
                id,
                if kind == "user_message_chunk" {
                    "user"
                } else {
                    "assistant"
                },
                json!(words),
                None,
                &Value::Null,
            );
            if kind == "agent_thought_chunk" {
                row.kind = LineKind::Thinking;
            }
            Some(row)
        }
        "image_dropped" => {
            let notes = u["notes"]
                .as_array()?
                .iter()
                .filter_map(text)
                .collect::<Vec<_>>()
                .join("\n");
            if notes.is_empty() {
                return None;
            }
            let mut row = line.item(id, "tool", json!(notes), None, &Value::Null);
            row.failed = true;
            Some(row)
        }
        "tool_call" => {
            let tool = ToolCall::new(call, &u["title"], u.get("rawInput"));
            Some(line.item(id, "assistant", Value::Null, Some(tool), call))
        }
        "tool_call_update" if matches!(u["status"].as_str(), Some("completed" | "failed")) => {
            let words = u["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|part| part["content"]["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let mut row = line.item(
                id,
                "tool",
                if words.is_empty() {
                    u["rawOutput"].clone()
                } else {
                    json!(words)
                },
                None,
                call,
            );
            row.failed = u["status"] == "failed";
            Some(row)
        }
        _ => None,
    }
}

/// The tool id stays fixed when the client replaces its title with a
/// human-readable description. A stream can have several calls in flight.
fn activity(active: &mut Activity, u: &Value, at: i64) {
    let Some(id) = text(&u["toolCallId"]) else {
        return;
    };
    match u["sessionUpdate"].as_str() {
        Some("tool_call") => {
            let tool = &u["_meta"]["x.ai/tool"];
            let name = text(&tool["name"]).or_else(|| text(&u["title"]));
            let (work, request) = match name {
                Some("run_terminal_command") => (Some(Work::Shell), None),
                Some("read_file" | "list_dir" | "grep") => (Some(Work::Read), None),
                Some("write" | "search_replace") => (Some(Work::Edit), None),
                Some("spawn_subagent") => (Some(Work::Agents), None),
                Some("ask_user_question") => (Some(Work::Question), Some("question")),
                Some("exit_plan_mode") => (None, Some("plan")),
                _ => (None, None),
            };
            active.open(Call {
                id: id.into(),
                work,
                request: request.map(str::to_owned),
                at,
                ..Default::default()
            });
        }
        Some("tool_call_update")
            if matches!(u["status"].as_str(), Some("completed" | "failed")) =>
        {
            active.close(id, at, u["status"] == "failed");
        }
        _ => {}
    }
}

impl Log {
    pub fn grok(&mut self, v: &Value) {
        if self
            .path
            .file_name()
            .is_none_or(|name| name != "updates.jsonl")
        {
            return;
        }
        let Some(u) = update(v) else {
            return;
        };
        let p = &v["params"];
        let Some(raw) = text(&p["sessionId"]) else {
            return;
        };
        self.own_id(raw);
        self.id = super::acp::session(raw);
        let meta = &p["_meta"];
        let Some(at) = timestamp(v) else {
            return;
        };
        self.clock(at);
        if let Some(model) = text(&u["_meta"]["modelId"]).or_else(|| text(&meta["modelId"])) {
            self.model = model.into();
        }
        let kind = text(&u["sessionUpdate"]);
        let event = event_id(v).unwrap_or_else(|| format!("o{}", self.meter_line_start));
        // A user chunk can omit promptId. The preceding submit event has
        // it, and a second Stop at session/close has no prompt at all.
        if kind == Some("hook_execution") && u["event_name"] == "user_prompt_submit" {
            self.source_state["submitted"] = u["prompt_id"].clone();
        }
        if prompt(u) {
            if let Some(prompt) = text(&u["content"]["text"]) {
                self.naming.prompt(prompt);
            }
            let submitted = self.source_state["submitted"].take();
            let index = &u["_meta"]["promptIndex"];
            if index.is_number()
                && self.source_state["index"] == *index
                && submitted.is_null()
                && self.source_state["turn"].is_string()
            {
                return;
            }
            self.source_state["index"] = index.clone();
            let turn = text(&meta["promptId"])
                .or_else(|| text(&submitted))
                .unwrap_or(&event);
            self.source_state["turn"] = json!(turn);
            self.live
                .activity
                .get_or_insert_with(Activity::default)
                .start();
            self.live
                .observe_source(turn, true, meta["turnStartMs"].as_i64(), at, None);
        }
        if kind != Some("turn_completed") {
            if let Some(turn) = text(&self.source_state["turn"]) {
                self.live.touch_source(turn, at);
                if matches!(kind, Some("tool_call" | "tool_call_update")) {
                    activity(
                        self.live.activity.get_or_insert_with(Activity::default),
                        u,
                        at,
                    );
                }
            }
            return;
        }
        let turn = text(&self.source_state["turn"])
            .or_else(|| text(&u["prompt_id"]))
            .unwrap_or(&event)
            .to_owned();
        self.source_state["turn"] = Value::Null;
        self.source_state["index"] = Value::Null;
        self.source_state["submitted"] = Value::Null;
        self.live.observe_source(&turn, false, None, at, outcome(u));
        if self.source_state["hasInference"] == true {
            return;
        }
        let usage = &u["usage"];
        let input = n(&usage["inputTokens"]);
        let read = n(&usage["cachedReadTokens"]
            .as_u64()
            .map(Value::from)
            .unwrap_or_else(|| usage["cacheReadTokens"].clone()));
        if read > input {
            return;
        }
        let model = usage["modelUsage"]
            .as_object()
            .filter(|o| o.len() == 1)
            .and_then(|o| o.keys().next())
            .unwrap_or(&self.model)
            .to_owned();
        self.count_source(
            format!("{}:{event}", self.id),
            &model,
            at,
            Usage {
                input: input - read,
                output: n(&usage["outputTokens"]),
                read,
                ..Usage::default()
            },
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_hooks_continuation_is_an_incoming_message() {
        let mut line = json!({"method":"_x.ai/session/update","params":{"update":{
        "sessionUpdate":"hook_execution","event_name":"stop","runs":[
          {"name":"global/other:stop[0].hooks[0]","status":{"blocked":true,"error":"blocked stop: hidden"}}
        ]}}});
        assert!(item(&line, 55).is_none());
        line["params"]["update"]["runs"][0]["name"] = json!("global/agent-hud:stop[0].hooks[0]");
        let words = item(&line, 55).unwrap();
        assert!(words.is_prompt);
        assert_eq!(words.text.as_deref(), Some("hidden"));
        assert!((TURNS.start)(&line).is_some());
    }

    #[test]
    fn live_calls_are_keyed_by_id_and_never_outlive_the_turn() {
        let mut log = Log::new("updates.jsonl".into(), "grok-cli");
        let line = |n: i64, update: Value| {
            json!({"method":"session/update","params":{"sessionId":"s",
            "_meta":{"eventId":format!("ev{n}"),"agentTimestampMs":1_790_000_000_000_i64+n},"update":update}})
        };
        log.grok(&line(
            1,
            json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"work"}}),
        ));
        log.grok(&line(
            2,
            json!({"sessionUpdate":"tool_call","toolCallId":"read","title":"read_file"}),
        ));
        log.grok(&line(3, json!({"sessionUpdate":"tool_call","toolCallId":"shell","title":"run_terminal_command"})));
        log.grok(&line(
            4,
            json!({"sessionUpdate":"tool_call_update","toolCallId":"shell","title":"Run command"}),
        ));
        assert_eq!(log.live.activity.as_ref().unwrap().calls.len(), 2);
        log.grok(&line(
            5,
            json!({"sessionUpdate":"tool_call_update","toolCallId":"shell","status":"failed"}),
        ));
        log.live.settle();
        let active = log.live.activity.as_ref().unwrap();
        assert_eq!(active.calls.len(), 1);
        assert!(active.work == Some(Work::Read));
        assert_eq!(log.live.turns.back().unwrap().observed, 1_790_000_000_005);
        log.grok(&line(
            6,
            json!({"sessionUpdate":"turn_completed","stop_reason":"cancelled"}),
        ));
        assert!(log.live.activity.as_ref().unwrap().calls.is_empty());
        let warning = item(
            &line(
                7,
                json!({"sessionUpdate":"image_dropped","notes":["Too small."]}),
            ),
            4,
        )
        .unwrap();
        assert!(warning.failed && !warning.is_prompt);
        assert_eq!(warning.text.as_deref(), Some("Too small."));
    }

    #[test]
    fn interjections_and_pictures_keep_the_prompt_that_the_hooks_know() {
        let mut log = Log::new("updates.jsonl".into(), "grok-cli");
        let line = |id: i64, u: Value| {
            json!({"method":"_x.ai/session/update","params":{"sessionId":"s",
            "_meta":{"eventId":format!("event{id}"),"agentTimestampMs":1_790_000_000_000_i64+id},"update":u}})
        };
        let user = |kind: &str| {
            json!({"sessionUpdate":"user_message_chunk","_meta":{"promptIndex":0},
            "content":{"type":kind,"text":"words"}})
        };
        log.grok(&line(1,json!({"sessionUpdate":"hook_execution","event_name":"user_prompt_submit","prompt_id":"prompt"})));
        log.grok(&line(2, user("text")));
        let image = line(3, user("image"));
        let steer = line(
            4,
            json!({"sessionUpdate":"user_message_chunk","_meta":{"interjection":true},
            "content":{"type":"text","text":"instructions around my words","_meta":{"displayText":"my words"}}}),
        );
        for v in [&image, &steer] {
            log.grok(v);
            assert!((TURNS.start)(v).is_none());
        }
        assert!(!item(&image, 0).unwrap().is_prompt);
        assert!(item(&steer, 0).unwrap().is_prompt);
        assert_eq!(item(&steer, 0).unwrap().text.as_deref(), Some("my words"));
        assert!(log.live.turns.back().unwrap().running);
        log.grok(&line(
            5,
            json!({"sessionUpdate":"turn_completed","prompt_id":"prompt","stop_reason":"end_turn"}),
        ));
        assert_eq!(log.live.turns.len(), 1);
        assert_eq!(log.live.turns[0].id.as_deref(), Some("prompt"));
        assert!(!log.live.turns[0].running);
    }
}
