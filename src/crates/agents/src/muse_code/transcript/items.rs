//! The rows a page of a Muse Code session's messages shows (`ITEMS`), read
//! from each line of its `session.jsonl`.
use super::{at, event, prompt_words, records};
use crate::transcript::items::{Items, Line, LineItem, ToolCall};
use serde_json::{json, Value};

/// What a Muse Code line shows: the prompt that starts a turn, the
/// assistant's committed message, its tool calls and their results. A
/// retained frame shows each record it holds.
pub static ITEMS: Items = Items { read: items };

fn items(value: &Value, offset: u64) -> Vec<LineItem> {
    records(value)
        .iter()
        .enumerate()
        .flat_map(|(index, record)| record_items(record, offset, index))
        .collect()
}

fn record_items(record: &Value, offset: u64, index: usize) -> Vec<LineItem> {
    let Some(event) = event(record) else {
        return Vec::new();
    };
    let id = record["id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("o{offset}-{index}"));
    let line = |prompt: bool| Line {
        parent: None,
        timestamp: at(record).and_then(crate::iso),
        prompt,
        origin: None,
    };
    match event["kind"].as_str() {
        Some("started") => match prompt_words(&event["prompt"]) {
            Some(words) => vec![line(true).item(id, "user", json!(words), None, &Value::Null)],
            None => Vec::new(),
        },
        Some("assistant_message_committed") => match prompt_words(&event["text"]) {
            Some(words) => {
                vec![line(false).item(id, "assistant", json!(words), None, &Value::Null)]
            }
            None => Vec::new(),
        },
        Some("assistant_tool_calls_committed") => event["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(call_index, call)| {
                // The arguments are a JSON string; a page shows them parsed
                // where they parse.
                let arguments = call["args"]
                    .as_str()
                    .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                    .or_else(|| call.get("args").cloned());
                line(false).item(
                    format!("{id}-{call_index}"),
                    "assistant",
                    Value::Null,
                    Some(ToolCall::new(
                        &call["call_id"],
                        &call["name"],
                        arguments.as_ref(),
                    )),
                    &call["call_id"],
                )
            })
            .collect(),
        Some("tool_result_batch_committed") => event["results"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(result_index, result)| {
                let output = result
                    .get("text")
                    .or_else(|| result.get("output"))
                    .cloned()
                    .unwrap_or(Value::Null);
                line(false).item(
                    format!("{id}-{result_index}"),
                    "tool",
                    output,
                    None,
                    &result["tool_call_id"],
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}
