//! A reader can request the stretch immediately before the feed's initial
//! read. The position and path always come from discovery, never the client.
use crate::{
    conversation::{
        older,
        replay::{Reading, Stretch},
    },
    conversation_feed::{Batch, Fact, Kind},
};
use agent_hud_agents::transcript::{items, native::Source};
use std::{
    collections::HashSet,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    pub source: String,
    pub session: String,
    pub path: PathBuf,
    pub before: u64,
}

impl History {
    /// Retrieve a particular receipt on disclosure. Positions are from the
    /// store, never from the browser. Recheck both identities after seeking:
    /// a client can rotate or rewrite its log.
    pub fn cli_run(
        &self,
        order: u64,
        call: &str,
        client: &str,
        result_offset: Option<u64>,
    ) -> Option<(agent_hud_agents::brand::cli::Invocation, String)> {
        use agent_hud_agents::{
            brand::cli,
            transcript::{actions, native},
        };
        let provider = items::for_path(&self.source, &self.path);
        let read = |offset| -> Option<serde_json::Value> {
            match provider.native.source {
                Source::Lines => {
                    let mut line = Vec::new();
                    BufReader::new(native::open(&self.path, offset).ok()?)
                        .take(crate::MAX_LINE as u64)
                        .read_until(b'\n', &mut line)
                        .ok()?;
                    serde_json::from_slice(&line).ok()
                }
                Source::Database(rows) => rows(&self.path, &self.session, Some(offset), 1)
                    .ok()?
                    .lines
                    .into_iter()
                    .find(|(at, _)| *at == offset)
                    .map(|(_, v)| v),
            }
        };
        let offset = order / 64;
        let line = read(offset)?;
        if let Some(execution) = provider.native.execution {
            let run = execution(&line)?;
            if run.id != call {
                return None;
            }
            let invocation = cli::from_argv(run.argv)?;
            return (invocation.client == client)
                .then(|| (invocation, run.output.unwrap_or_default().to_owned()));
        }
        let mut invocation = None;
        for item in (provider.read)(&line, offset) {
            let Some(tool) = item.tool else { continue };
            if tool.id.as_deref().unwrap_or(&item.id) == call {
                actions::with_shell(&tool.name, &tool.arguments, |cmd| {
                    invocation = cli::from_command(cmd)
                });
                break;
            }
        }
        let invocation = invocation.filter(|run| run.client == client)?;
        let at = result_offset?;
        let result = (provider.read)(&read(at)?, at)
            .into_iter()
            .find(|row| row.tool.is_none() && row.tool_call_id.as_deref() == Some(call))?;
        Some((invocation, result.text.unwrap_or_default()))
    }

    pub fn previous(&mut self, cutoff: i64) -> Result<Batch, String> {
        let end = self.before;
        let mut page = match items::for_path(&self.source, &self.path).native.source {
            Source::Database(read) => {
                older::database(&self.path, end, &self.source, &self.session, None, read)?
            }
            Source::Lines if self.source == "codex" => {
                codex(&self.path, end).map_err(|e| e.to_string())?
            }
            Source::Lines => older::file(&self.path, end, &self.source, None)?,
        };
        let expired: HashSet<_> = page
            .facts
            .iter()
            .filter_map(|fact| match fact {
                Fact::TurnStarted {
                    turn,
                    at_ms: Some(at),
                    ..
                } if *at < cutoff => Some(turn.clone()),
                _ => None,
            })
            .collect();
        self.before = page
            .first
            .filter(|pos| *pos < end && expired.is_empty())
            .unwrap_or_default();
        page.facts.retain(|fact| match fact {
            Fact::TurnStarted { turn, .. } | Fact::TurnEnded { turn, .. } => {
                !expired.contains(turn)
            }
            Fact::Item(item) => {
                item.turn.as_ref().is_some_and(|t| !expired.contains(t))
                    && matches!(item.kind, Kind::Text | Kind::Timeline)
            }
        });
        Ok(Batch {
            source: self.source.clone(),
            session: self.session.clone(),
            path: self.path.clone(),
            end_offset: end,
            facts: page.facts,
        })
    }
}

/// A single persistent Codex turn can be hundreds of MiB. Work backwards
/// through complete lines to its real start. Keep only records needed for the
/// timeline, then use the same chronological parser as the live feed.
fn codex(path: &Path, end: u64) -> std::io::Result<Stretch> {
    let mut file = File::open(path)?;
    let mut stop = end.min(file.metadata()?.len());
    let mut rows = Vec::new();
    let mut line = Vec::new();
    let mut first = None;
    while stop > 0 {
        let from = stop.saturating_sub(4 * 1024 * 1024);
        file.seek(SeekFrom::Start(from.saturating_sub(1)))?;
        let mut reader =
            BufReader::with_capacity(128 * 1024, (&mut file).take(stop - from.saturating_sub(1)));
        let mut here = from;
        if from > 0 {
            line.clear();
            here = from - 1 + reader.read_until(b'\n', &mut line)? as u64;
        }
        // Leave the leading partial row for the next window. When it
        // fills the whole window, advance past that oversized row.
        let edge = here.min(stop);
        let mut slice = Vec::new();
        while here < stop {
            line.clear();
            let n = reader.read_until(b'\n', &mut line)?;
            if n == 0 {
                break;
            }
            let offset = here;
            here += n as u64;
            if n > crate::MAX_LINE || line.last() != Some(&b'\n') {
                continue;
            }
            let Ok(text) = std::str::from_utf8(&line) else {
                continue;
            };
            // Native rollouts put record types first. Also accept records
            // reserialized with the outer type at the end.
            let head = text.get(..384).unwrap_or(text);
            if !(head.contains("\"task_started\"")
                || head.contains("\"task_complete\"")
                || head.contains("\"turn_aborted\"")
                || (head.contains("\"response_item\"") && head.contains("\"message\""))
                || (text.trim_end().ends_with("\"response_item\"}")
                    && text.contains("\"message\""))
                || (head.contains("\"function_call\"")
                    && text.contains("send_message_to_user_async"))
                || (head.contains("\"function_call_output\"") && text.contains("accepted"))
                || (head.contains("\"item_completed\"") && text.contains("\"CommandExecution\"")))
            {
                continue;
            }
            let Ok(mut value) = serde_json::from_str::<serde_json::Value>(text) else {
                continue;
            };
            if value["type"] == "event_msg" && value["payload"]["type"] == "task_started" {
                first.get_or_insert(offset);
            }
            if value["payload"]["role"] == "developer" {
                continue;
            }
            // A command can carry a whole file or an image in its output.
            // Never keep that while looking for the beginning of the turn.
            if let Some(payload) = value.get_mut("payload") {
                if let Some(item) = payload.get_mut("item").and_then(|i| i.as_object_mut()) {
                    item.remove("aggregated_output");
                }
                if let Some(parts) = payload.get_mut("content").and_then(|c| c.as_array_mut()) {
                    parts.retain(|part| part["type"] != "input_image");
                }
            }
            slice.push((offset, value));
        }
        // Include small neighbouring turns within this window as well.
        rows.extend(slice.into_iter().rev());
        if edge == 0 {
            first = None;
            break;
        }
        if first.is_some() {
            break;
        }
        stop = if edge == stop { from } else { edge };
    }
    let mut reading = Reading::default();
    for (offset, value) in rows.into_iter().rev() {
        if offset >= first.unwrap_or_default() {
            reading.line("codex", &value, offset);
        }
    }
    let mut page = reading.end(None);
    page.first = first;
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::native::Location;
    use serde_json::json;

    #[test]
    fn backfill_crosses_windows_and_leaves_the_live_cursor_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rollout.jsonl");
        let start = |id| json!({"type":"event_msg","timestamp":1,"payload":{"type":"task_started","turn_id":id}});
        let text = |words| {
            json!({"type":"response_item","timestamp":2,"payload":{"type":"message",
            "role":"user","content":[{"type":"input_text","text":words}]}})
        };
        let padding = format!("{}\n", json!({"padding":"x".repeat(96 * 1024)}));
        let old = format!(
            "{}\n{}\n{}{}\n",
            start("old"),
            text("prompt"),
            padding.repeat(55),
            text("steer")
        );
        let new = format!(
            "{}\n{}\n{}",
            start("new"),
            text("latest"),
            padding.repeat(23)
        );
        std::fs::write(&path, format!("{old}{new}")).unwrap();
        let log = Location {
            path: path.clone(),
            source: "codex".into(),
            session: "one".into(),
            updated: 0,
            end: None,
        };
        let (live, facts, _) = log.next(None).unwrap().unwrap();
        assert_eq!(live.earlier, Some(old.len() as u64));
        assert!(matches!(&facts[..], [Fact::TurnStarted{turn,..}] if turn=="new"));
        let mut history = History {
            path,
            source: log.source.clone(),
            session: log.session.clone(),
            before: live.earlier.unwrap(),
        };
        let batch = history.previous(0).unwrap();
        assert!(
            matches!(&batch.facts[..], [Fact::TurnStarted{turn,prompt:Some(prompt),..},Fact::Item(steer)]
            if turn=="old" && prompt=="prompt" && steer.text=="steer")
        );
        assert_eq!(history.before, 0);
        assert!(log.next(Some(&live)).unwrap().is_none());
    }
}
