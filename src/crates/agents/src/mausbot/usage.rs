//! Parse native MausBot usage records without reading the filesystem.
use super::id_part;
use crate::Usage;
use chrono::{DateTime, Utc};
use serde::Deserialize;

#[derive(Debug, PartialEq)]
pub struct Turn {
    pub session: String,
    pub id: String,
    pub model: String,
    pub started: i64,
    pub ended: i64,
    pub tokens: Usage,
    pub context: Option<u64>,
    pub cost: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    at: DateTime<Utc>,
    started_at: Option<DateTime<Utc>>,
    bot_id: String,
    thread_id: String,
    turn_id: Option<String>,
    #[serde(default)]
    model: Option<String>,
    input: u64,
    output: u64,
    #[serde(default)]
    cached_input: Option<u64>,
    context_tokens: Option<u64>,
    cost_usd: Option<f64>,
}

impl Row {
    fn turn(self, index: usize) -> Option<Turn> {
        if !id_part(&self.bot_id) || !id_part(&self.thread_id) {
            return None;
        }
        let cache = self.cached_input.unwrap_or(0).min(self.input);
        Some(Turn {
            session: format!("mausbot:{}/{}", self.bot_id, self.thread_id),
            // Older rows and auxiliary model calls may have no turn ID.
            id: self
                .turn_id
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| format!("ledger:{}:{index}", self.at.timestamp_millis())),
            model: self.model.unwrap_or_default(),
            started: self.started_at.unwrap_or(self.at).timestamp_millis(),
            ended: self.at.timestamp_millis(),
            tokens: Usage {
                input: self.input - cache,
                read: cache,
                output: self.output,
                ..Default::default()
            },
            context: self.context_tokens,
            cost: self
                .cost_usd
                .filter(|cost| cost.is_finite() && *cost >= 0.0),
        })
    }
}

pub fn read_line(line: &str, index: usize) -> Option<Turn> {
    serde_json::from_str::<Row>(line).ok()?.turn(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ledger_cached_input_is_part_of_input_and_zero_cost_is_preserved() {
        let line = r#"{"at":"2026-11-30T08:00:00Z","botId":"boss","threadId":"thread","turnId":"turn","input":100,"cachedInput":75,"output":9,"costUsd":0}"#;
        let turn = serde_json::from_str::<Row>(line).unwrap().turn(0).unwrap();
        assert_eq!(turn.session, "mausbot:boss/thread");
        assert_eq!(turn.tokens.total(), 109);
        assert_eq!(turn.tokens.input, 25);
        assert_eq!(turn.tokens.read, 75);
        assert_eq!(turn.cost, Some(0.0));
        let line = line.replace("costUsd\":0", "costUsd\":null");
        assert_eq!(
            serde_json::from_str::<Row>(&line)
                .unwrap()
                .turn(0)
                .unwrap()
                .cost,
            None
        );
    }
    #[test]
    fn ledger_keeps_usage_rows_without_a_turn_id() {
        let line = r#"{"at":"2026-11-30T08:00:00Z","botId":"boss","threadId":"thread","input":100,"output":9}"#;
        let row = || serde_json::from_str::<Row>(line).unwrap();
        let first = row().turn(0).unwrap();
        let second = row().turn(1).unwrap();
        assert_eq!(first.tokens.total(), 109);
        assert_ne!(first.id, second.id);
    }
}
