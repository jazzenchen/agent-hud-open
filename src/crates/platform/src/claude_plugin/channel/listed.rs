//! What the plugin in a session says of it beside its check-in: which
//! channel version it runs, whether it takes a steer, whether it can ask the
//! Claude app to archive a session, and the slash commands Claude Code lists
//! there.
use super::super::valid_name;
use super::ClaudeChannel;
use serde_json::Value;
use std::fs;

impl ClaudeChannel {
    /// What the plugin in `session` carries (`channelVersion` of its
    /// check-in): 3 and later run a model, a thinking level and a slash
    /// command a message names. None where it has not checked in or ended.
    pub fn channel_version(&self, session: &str) -> Option<u64> {
        let check_in = self.check_in(session)?;
        Some(check_in["channelVersion"].as_u64().unwrap_or(1))
    }

    /// Whether the plugin in `session` puts words into a turn in progress
    /// (`steers` of its check-in): not one from before it did, nor one in a
    /// Claude Code that takes none there. A flag and no channel version, as
    /// a session in the Claude app takes a steer and checks in as words only.
    pub fn takes_steer(&self, session: &str) -> bool {
        self.check_in(session)
            .is_some_and(|check_in| check_in["steers"] == true)
    }

    /// Whether the plugin in `session` can ask the Claude app to archive a
    /// session or to restore one (`archives` of its check-in): only one in a
    /// session the app runs, where its own session tools are.
    pub(crate) fn archives(&self, session: &str) -> bool {
        self.check_in(session)
            .is_some_and(|check_in| check_in["archives"] == true)
    }

    /// The last check-in of `session`, however long ago; none once it ended.
    pub(super) fn check_in(&self, session: &str) -> Option<Value> {
        if !valid_name(session) {
            return None;
        }
        let path = self
            .directory()
            .join("sessions")
            .join(format!("{session}.json"));
        let value: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        value.get("ended").is_none().then_some(value)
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
