//! Decode conversation pages and live appends with the same provider rules.
use crate::{
    checkpoints::LogHead,
    conversation_collect::{order, timestamp, Gathered},
    conversation_feed::{Fact, Item, TimelineEvent},
};
use agent_hud_agents::transcript::{items, turns};
use serde_json::Value;
use std::{collections::HashMap, path::Path};

/// What a stretch held.
pub(crate) struct Stretch {
    pub facts: Vec<Fact>,
    /// Where the line that starts its first turn begins; None where no turn
    /// starts in it.
    pub first: Option<u64>,
}

/// Gathers a stretch's facts line by line. A turn ends where the next
/// begins; the last one ends as the session's live facts say.
#[derive(Default, Clone)]
pub(super) struct Reading {
    gathered: Gathered,
    turn: Option<String>,
    pub(super) first: Option<u64>,
    ended: bool,
    /// A successful call and its receipt can arrive in different polls.
    pending: HashMap<String, Item>,
}

impl Reading {
    pub(super) fn take(&mut self) -> Vec<Fact> {
        std::mem::take(&mut self.gathered.facts)
    }
    /// Takes in the line at `here`.
    pub(super) fn line(&mut self, source: &str, value: &Value, here: u64) {
        let at_ms = timestamp(value);
        let provider = items::of(source);
        let entries = (provider.read)(value, here);
        let mut starts = false;
        if let Some(begun) = (turns::of(source).start)(value) {
            let begins = begun.whole || begun.started.is_some() || self.turn.is_none();
            if begins && begun.turn.is_some() && begun.turn != self.turn {
                // The provider knows the turn's clock. Grok's envelope
                // timestamp is in seconds, its native start in milliseconds.
                let at_ms = begun
                    .started
                    .as_ref()
                    .and_then(agent_hud_agents::transcript::at)
                    .or(at_ms);
                self.pending.clear();
                if let Some(ended) = self.turn.take().filter(|_| !self.ended) {
                    self.gathered.facts.push(Fact::TurnEnded {
                        turn: ended,
                        at_ms,
                        outcome: None,
                    });
                }
                self.turn = begun.turn.clone();
                self.ended = false;
                self.first.get_or_insert(here);
                starts = true;
                self.gathered.started(
                    self.turn.clone().unwrap_or_default(),
                    entries.iter().find(|entry| entry.is_prompt),
                    at_ms,
                );
            }
        }
        let turn = &self.turn;
        self.gathered
            .entries(source, &entries, turn, here, at_ms, starts);
        if let Some((turn, end)) = turn
            .as_ref()
            .zip((provider.native.ended)(value))
            .filter(|(turn, end)| end.turn.is_none_or(|id| id == turn.as_str()))
        {
            self.ended = true;
            self.gathered.facts.push(Fact::TurnEnded {
                turn: turn.clone(),
                at_ms: end.at_ms.or(at_ms),
                outcome: Some(end.outcome.into()),
            });
        }
        if let Some(run) = provider
            .native
            .execution
            .and_then(|execution| execution(value))
        {
            if let Some(task) = agent_hud_agents::brand::cli::from_argv(run.argv) {
                let event = TimelineEvent::Cli {
                    client: task.client.into(),
                    failed: run.failed,
                    completed_at_ms: run.completed_at_ms.or(at_ms),
                    result_offset: None,
                };
                self.gathered.facts.push(Fact::Item(event.receipt(
                    turn.clone(),
                    run.id,
                    order(here, 0),
                    run.started_at_ms.or(at_ms),
                )));
            }
        }
        if source == "codex" {
            self.codex(value, here, at_ms);
        }
    }

    fn codex(&mut self, value: &Value, here: u64, at_ms: Option<i64>) {
        let payload = &value["payload"];
        if value["type"] != "response_item" {
            return;
        }
        let Some(call) = payload["call_id"].as_str() else {
            return;
        };
        match payload["type"].as_str() {
            Some("function_call") if payload["name"] == "send_message_to_user_async" => {
                if let Some(text) = object(&payload["arguments"])["message"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    self.pending.insert(
                        call.into(),
                        TimelineEvent::Message(text.into()).receipt(
                            self.turn.clone(),
                            call,
                            order(here, 0),
                            at_ms,
                        ),
                    );
                }
            }
            Some("function_call_output") => {
                if let Some(item) = self.pending.remove(call) {
                    if object(&payload["output"])["accepted"] == true {
                        self.gathered.facts.push(Fact::Item(item));
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn end(mut self, log: Option<&LogHead>) -> Stretch {
        let end = log
            .and_then(|log| log.live.turns.back())
            .filter(|last| !last.running)
            .and_then(|last| Some((last.id.clone()?, last.outcome.clone())));
        self.finish(end.as_ref());
        Stretch {
            facts: self.gathered.facts,
            first: self.first,
        }
    }
}

fn object(value: &Value) -> Value {
    match value.as_str() {
        Some(text) => serde_json::from_str(text).unwrap_or_default(),
        None => value.clone(),
    }
}

impl Reading {
    pub(super) fn finish(&mut self, end: Option<&(String, Option<String>)>) {
        if self.ended {
            return;
        }
        if let Some((turn, outcome)) = end.filter(|(id, _)| self.turn.as_ref() == Some(id)) {
            self.gathered.facts.push(Fact::TurnEnded {
                turn: turn.clone(),
                at_ms: None,
                outcome: outcome.clone(),
            });
        }
    }
    pub(super) fn read(
        &mut self,
        source: &str,
        path: &Path,
        start: Option<u64>,
        from: u64,
        to: u64,
    ) -> Result<u64, String> {
        let mut partial = source == "codex" && start.is_none() && from > 0;
        items::of(source).native.visit_lines(
            path,
            start,
            from,
            to,
            crate::MAX_LINE,
            |value, here| {
                self.line(source, value, here);
                if partial && self.turn.is_some() {
                    // A tail inside a turn has no prompt. Its next user
                    // message is a steer, including after a later append.
                    if value["payload"]["type"] != "task_started" {
                        self.gathered.awaiting = None;
                    }
                    partial = false;
                }
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation_feed::Kind;
    use serde_json::json;

    #[test]
    fn grok_replay_uses_the_native_clock_and_keeps_an_interjection_in_its_turn() {
        let mut reading = Reading::default();
        let at = 1_798_826_366_099_i64;
        let message = |i: i64, insert: bool, text: &str| {
            json!({"method":"_x.ai/session/update", "timestamp":1_798_826_368,
                "timestamp_us":1_798_826_368_404_131_i64+i,"params":{
                "_meta":{"eventId":format!("event-{i}"),"agentTimestampMs":at+i},
                "update":{"sessionUpdate":"user_message_chunk","_meta":{"interjection":insert},
                    "content":{"type":"text","text":"wrapped","_meta":{"displayText":text}}}}})
        };
        reading.line("grok-cli", &message(0, false, "prompt"), 0);
        reading.line("grok-cli", &message(1, true, "insert"), 100);
        let facts = reading.take();
        let [Fact::TurnStarted {
            turn,
            prompt,
            at_ms,
            ..
        }, Fact::Item(item)] = facts.as_slice()
        else {
            panic!("expected one prompt and one interjection: {facts:?}");
        };
        assert_eq!(*at_ms, Some(at));
        assert_eq!(prompt.as_deref(), Some("prompt"));
        assert_eq!(item.turn.as_ref(), Some(turn));
        assert_eq!(item.at_ms, Some(at + 1));
        assert_eq!(item.text, "insert");
    }

    #[test]
    fn grok_cli_ends_the_logged_turn_before_the_next_message() {
        // The user chunk has only an eventId. The completed update names
        // the request submitted to the CLI, a different identifier.
        let mut reading = Reading::default();
        let at = 1_798_826_366_099_i64;
        for (i, (reason, expected)) in [
            ("cancelled", "interrupted"),
            ("end_turn", "completed"),
            ("interrupted", "interrupted"),
        ]
        .into_iter()
        .enumerate()
        {
            let start = at + 10_000 * i as i64;
            let written = start * 1000;
            let before = json!({"method":"session/update", "timestamp_us":written, "params":{
                "_meta":{"eventId":"event-5","agentTimestampMs":start},
                "update":{"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"ask"}}}});
            reading.line("grok-cli", &before, 200 * i as u64);
            assert!(matches!(&reading.take()[..], [Fact::TurnStarted { .. }]));
            let done = json!({"method":"_x.ai/session/update","params":{
                "_meta":{"eventId":"event-9","agentTimestampMs":start+100},
                "update":{"sessionUpdate":"turn_completed","prompt_id":"another-id","stop_reason":reason}}});
            reading.line("grok-cli", &done, 200 * i as u64 + 100);
            reading.finish(None);
            let facts = reading.take();
            assert!(
                matches!(&facts[..], [Fact::TurnEnded {turn, outcome:Some(s), at_ms:Some(t)}]
                if *turn == format!("event-5@{written}") && s == expected && *t == start + 100),
                "{facts:?}"
            );
        }
    }

    #[test]
    fn claude_shell_results_confirm_the_target_once_at_the_call_position() {
        let mut reading = Reading::default();
        reading.line("claude", &json!({"type":"user","uuid":"u","promptId":"p","message":{"role":"user","content":"hello"}}), 0);
        let task = format!("codex exec '{}'", "x".repeat(4096));
        reading.line(
            "claude",
            &json!({"type":"assistant","uuid":"m","message":{"role":"assistant","content":[
                {"type":"tool_use","id":"call","name":"Bash","input":{"command":task}},
                {"type":"tool_use","id":"other","name":"Bash","input":{"command":"codex -p daily"}}
            ]}}),
            100,
        );
        let confirmed = |facts: Vec<Fact>| {
            facts
                .into_iter()
                .filter_map(|fact| match fact {
                    Fact::Item(item) if item.kind == Kind::Timeline => Some(item),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(confirmed(reading.take()).is_empty());
        let result = |id| {
            json!({"type":"user","uuid":"r","message":{"role":"user","content":[
                {"type":"tool_result","tool_use_id":id,"is_error":true,"content":"failed"}
            ]}})
        };
        reading.line("claude", &result("other"), 200);
        reading.line("claude", &result("call"), 300);
        reading.line("claude", &result("call"), 400);
        let receipts = confirmed(reading.take());
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0].order, order(100, 0));
        assert_eq!(
            object(&json!(receipts[0].detail)),
            json!({"cli":{"client":"codex","failed":true,"completed_at_ms":null,"result_offset":300}})
        );
    }

    #[test]
    fn a_codex_shell_tool_and_its_process_have_only_one_owner() {
        let mut reading = Reading::default();
        for (i, value) in [
            json!({"type":"response_item","payload":{"type":"function_call","call_id":"c","name":"exec_command","arguments":{"cmd":"claude -p 'test'"}}}),
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"c","output":"done"}}),
            json!({"type":"event_msg","payload":{"type":"item_completed","started_at_ms":100,"item":{"id":"p","type":"CommandExecution","command":["claude","-p","test"],"status":"completed","exit_code":0}}}),
        ].into_iter().enumerate() {
            reading.line("codex", &value, i as u64 * 100);
        }
        let facts = reading.take();
        let mut receipts = facts.iter().filter_map(|fact| match fact {
            Fact::Item(item) if item.kind == Kind::Timeline => Some(item),
            _ => None,
        });
        let receipt = receipts.next().unwrap();
        assert_eq!(receipt.id, "timeline:p");
        assert_eq!(receipt.at_ms, Some(100));
        assert!(receipts.next().is_none());
    }

    #[test]
    fn codex_receipt_survives_a_poll_but_not_a_turn_change() {
        let mut reading = Reading::default();
        let start = |turn| json!({"type":"event_msg","timestamp":"2026-01-01T00:00:00Z","payload":{"type":"task_started","turn_id":turn}});
        let send = |id| {
            json!({"type":"response_item","payload":{"type":"function_call",
            "call_id":id,"name":"send_message_to_user_async","arguments":{"message":"news"}}})
        };
        let ack = |id| {
            json!({"type":"response_item","payload":{"type":"function_call_output",
            "call_id":id,"output":{"accepted":true}}})
        };
        reading.line("codex", &start("first"), 0);
        reading.line("codex", &send("a"), 100);
        let timeline = |fact: &Fact| {
            matches!(
                fact,
                Fact::Item(Item {
                    kind: Kind::Timeline,
                    ..
                })
            )
        };
        assert!(!reading.take().iter().any(timeline));
        reading.line("codex", &ack("a"), 200);
        reading.line("codex", &ack("a"), 300);
        let facts = reading.take();
        assert_eq!(facts.iter().filter(|f| timeline(f)).count(), 1);
        assert!(facts.iter().any(|f| matches!(f, Fact::Item(item) if item.kind==Kind::Timeline && item.order==order(100,0))));
        reading.line("codex", &send("b"), 400);
        reading.line("codex", &start("second"), 500);
        reading.line("codex", &ack("b"), 600);
        assert!(!reading.take().iter().any(timeline));
    }
}
