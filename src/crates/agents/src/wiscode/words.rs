//! Explicit transcript pages only. The background ingestor never reads words.
use crate::transcript::items::{Items, Line, LineItem};
use crate::transcript::metering::date_ms;
use serde_json::{json, Value};

pub(super) static ITEMS: Items = Items { read };

/// The exact native turn and logical session bound to this visible message.
pub fn message_turn(session: &str, value: &Value) -> Option<String> {
    if value["type"] != "runtime.content" {
        return None;
    }
    let session = session.strip_prefix("wiscode:")?;
    let reference = &value["turnRef"];
    let generation = value["generation"].as_u64().filter(|number| *number > 0)?;
    let task = reference["clientTaskId"]
        .as_str()
        .filter(|id| super::valid_task_id(id))?;
    (value["provider"] == "codex"
        && value["logicalSessionId"] == session
        && reference["logicalSessionId"] == session
        && reference["generation"].as_u64() == Some(generation)
        && crate::claude::transcript::uuid(session))
    .then(|| format!("{generation}:{task}"))
}

fn read(value: &Value, offset: u64) -> Vec<LineItem> {
    if value["type"] != "runtime.content" || value["mode"] != "replace" {
        return Vec::new();
    }
    let role = value["role"].as_str().unwrap_or_default();
    let text = match role {
        "user" if value["sourceEventVariant"] == "runtime.content:user:0" => value["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        "assistant"
            if value["isFinal"] == true
                && value["sourceEventVariant"] == "runtime.content:assistant:turn.completed:0" =>
        {
            value["content"].as_str().unwrap_or_default().to_owned()
        }
        _ => return Vec::new(),
    };
    if text.trim().is_empty() {
        return Vec::new();
    }
    let line = Line {
        parent: None,
        timestamp: value["occurredAt"]
            .as_str()
            .filter(|stamp| date_ms(stamp).is_some())
            .map(str::to_owned),
        prompt: role == "user",
        origin: None,
    };
    vec![line.item(format!("o{offset}"), role, json!(text), None, &Value::Null)]
}
