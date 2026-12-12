//! What the plugin in a session says of it beside its check-in: which
//! channel version it runs, and the slash commands Claude Code lists there.
use super::super::valid_name;
use super::ClaudeChannel;
use serde_json::Value;
use std::fs;

impl ClaudeChannel {
    /// What the plugin in `session` carries (`channelVersion` of its
    /// check-in): 3 and later run a model, a thinking level and a slash
    /// command a message names. None where it has not checked in or ended.
    pub fn channel_version(&self, session: &str) -> Option<u64> {
        if !valid_name(session) {
            return None;
        }
        let path = self
            .directory()
            .join("sessions")
            .join(format!("{session}.json"));
        let value: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        if value.get("ended").is_some() {
            return None;
        }
        Some(
            value
                .get("channelVersion")
                .and_then(Value::as_u64)
                .unwrap_or(1),
        )
    }

    /// The slash commands `session`'s plugin found there, as Claude Code
    /// lists them (`$.command.list()`): `{name, description, source}`.
    /// Empty where it wrote none.
    pub fn commands(&self, session: &str) -> Vec<Value> {
        if !valid_name(session) {
            return Vec::new();
        }
        let path = self
            .directory()
            .join("commands")
            .join(format!("{session}.json"));
        let Some(value) = fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            return Vec::new();
        };
        match value.get("commands") {
            Some(Value::Array(list)) => list.clone(),
            _ => Vec::new(),
        }
    }
}
