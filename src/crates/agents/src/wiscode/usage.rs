use super::Event;
use crate::{Log, Usage};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const PENDING: &str = "wiscodePendingUsage";
pub const OBSERVED: &str = "wiscodeUsageObserved";
pub const CONTEXT: &str = "wiscodeContext";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TurnRef<'a> {
    logical_session_id: &'a str,
    generation: u64,
    client_task_id: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct NativeUsage {
    input_tokens: u64,
    output_tokens: u64,
    cached_input_tokens: u64,
    cache_creation_input_tokens: u64,
    total_tokens: u64,
}

#[derive(Deserialize)]
pub(super) struct NativeContext {
    used: u64,
    total: u64,
}

#[derive(Deserialize, Serialize)]
struct PendingUsage {
    turn_id: String,
    at: i64,
    usage: Usage,
}

impl NativeUsage {
    fn split(&self) -> Option<Usage> {
        // The WisCode Codex backend normalizes input to include both cache
        // categories. The HUD stores those separately; count each token once.
        if self.total_tokens > (1 << 53) - 1
            || self.input_tokens.checked_add(self.output_tokens)? != self.total_tokens
        {
            return None;
        }
        Some(Usage {
            input: self
                .input_tokens
                .checked_sub(self.cached_input_tokens)?
                .checked_sub(self.cache_creation_input_tokens)?,
            output: self.output_tokens,
            read: self.cached_input_tokens,
            write: self.cache_creation_input_tokens,
            // WisCode reports output inclusive, with no verified reasoning split.
            reasoning: 0,
        })
    }
}

pub(super) fn new_turn(log: &mut Log) {
    log.source_state[PENDING] = Value::Null;
}

pub(super) fn observe(log: &mut Log, event: &Event<'_>, at: i64) {
    let Some(reference) = &event.turn_ref else {
        return;
    };
    if reference.logical_session_id != event.logical_session_id
        || reference.generation != event.generation
    {
        return;
    }
    let turn_id = format!("{}:{}", reference.generation, reference.client_task_id);
    if !log
        .live
        .turns
        .back()
        .is_some_and(|turn| turn.running && turn.id.as_deref() == Some(turn_id.as_str()))
    {
        return;
    }
    if let Some(usage) = event.usage.as_ref().and_then(NativeUsage::split) {
        // Native token records describe the whole turn. A later report for
        // that turn replaces this pending value; it is never added twice.
        log.source_state[PENDING] = json!(PendingUsage { turn_id, at, usage });
    }
    if let Some(context) = event
        .context_usage
        .as_ref()
        .filter(|context| context.total > 0 && context.used <= context.total)
    {
        log.source_state[CONTEXT] = json!([context.used, context.total]);
    }
}

pub(super) fn close_turn(log: &mut Log, session: &str, turn_id: &str) {
    let pending = std::mem::take(&mut log.source_state[PENDING]);
    let Ok(pending) = serde_json::from_value::<PendingUsage>(pending) else {
        return;
    };
    if pending.turn_id != turn_id
        || log
            .live
            .turns
            .back()
            .is_none_or(|turn| turn.running || turn.id.as_deref() != Some(turn_id))
        || log
            .usage
            .total()
            .checked_add(pending.usage.total())
            .is_none()
    {
        return;
    }
    // The journal does not attribute a historical token report to a model.
    // WisCode's current session model might have changed since that turn.
    log.count_source(
        format!("wiscode:{session}:{turn_id}"),
        "Unknown",
        pending.at,
        pending.usage,
        false,
    );
    log.source_state[OBSERVED] = json!(true);
}
