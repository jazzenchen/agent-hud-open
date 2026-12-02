//! The name of the call that read a message (`readCall` in its file): a read
//! whose answer was lost is asked again by that name and gets the same
//! messages, as a send asked again by its name is sent once.
use super::{read, Reading, Steers};
use crate::claude_plugin::write_json;
use serde_json::{json, Value};
use std::fs;

impl Steers {
    /// Writes down that the call `call` read `read`. Each file is the
    /// reader's alone once claimed, so nothing else writes it meanwhile.
    pub(super) fn name_read(&self, key: &str, readings: &[Reading], call: &str) {
        for reading in readings {
            let Ok(file) = self.channel.prompt(key, &reading.id) else {
                continue;
            };
            if let Some(mut value) = read::<Value>(&file) {
                value["readCall"] = json!(call);
                let _ = write_json(&file, &value);
            }
        }
    }

    /// What the call `call` read, oldest first: in `session`'s folder, or in
    /// any Codex session's when the caller is not named.
    pub fn read_by(&self, session: Option<&str>, call: &str) -> Vec<Reading> {
        let keys = match session {
            Some(session) => Self::key(session).into_iter().collect::<Vec<_>>(),
            None => fs::read_dir(self.channel.directory().join("prompts"))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.starts_with("codex--"))
                .collect(),
        };
        keys.iter()
            .flat_map(|key| self.left(key))
            .filter(|(_, value)| value["readCall"] == call)
            .filter_map(|(id, value)| {
                Some(Reading {
                    id,
                    turn: value["turn"].as_str()?.to_owned(),
                    text: value["text"].as_str()?.to_owned(),
                })
            })
            .collect()
    }
}
