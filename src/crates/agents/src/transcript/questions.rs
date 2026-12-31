//! Words for questions observed in a transcript. Only the line offset is
//! checkpointed. A log never grants the right to answer a request.
use super::{live::Call, text, LiveLog};
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn parts(input: &Value) -> Vec<Value> {
    input["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|q| q["isSecret"] != true)
        .filter_map(|q| {
            let question = text(&q["question"])?;
            let options = q["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| text(&o["label"]))
                .collect::<Vec<_>>();
            Some(json!({"question":question,"options":options}))
        })
        .collect()
}

pub(crate) fn line(path: &Path, offset: u64) -> Option<Value> {
    use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut line = Vec::new();
    BufReader::new(file.take(64 << 10))
        .read_until(b'\n', &mut line)
        .ok()?;
    if line.last() != Some(&b'\n') {
        return None;
    }
    serde_json::from_slice(&line).ok()
}

impl LiveLog {
    pub(super) fn question_calls(&self) -> impl Iterator<Item = &Call> {
        self.activity
            .iter()
            .flat_map(|a| a.calls.iter().chain(&a.async_questions))
            .filter(|c| c.request.as_deref() == Some("question"))
    }

    pub(super) fn question_calls_mut(&mut self) -> impl Iterator<Item = &mut Call> {
        self.activity
            .iter_mut()
            .flat_map(|a| a.calls.iter_mut().chain(&mut a.async_questions))
            .filter(|c| c.request.as_deref() == Some("question"))
    }

    /// Re-read only lines that still have open questions. Check the identity
    /// again in case the file was replaced between checkpoint and restart.
    pub fn restore_questions(&mut self, path: &Path, source: &str) {
        let mut cached = None;
        for call in self.question_calls_mut() {
            let Some(offset) = call.question_offset else {
                continue;
            };
            if !matches!(cached, Some((at, _)) if at == offset) {
                cached = Some((offset, line(path, offset)));
            }
            let Some((_, Some(value))) = &cached else {
                continue;
            };
            call.questions = if source == "codex" {
                crate::codex::question_words(value, &call.id)
            } else if super::claude_lines(source) {
                value["message"]["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|block| {
                        block["type"] == "tool_use"
                            && block["id"] == call.id
                            && block["name"] == "AskUserQuestion"
                    })
                    .map(|block| parts(&block["input"]))
                    .unwrap_or_default()
            } else if source == "kimi"
                && value["type"] == "interaction.request"
                && value["id"] == call.id
            {
                parts(&value["request"])
            } else {
                Vec::new()
            };
        }
    }
}
