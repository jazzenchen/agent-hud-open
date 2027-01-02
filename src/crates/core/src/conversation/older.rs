//! What was said in a session of any age, read from its agent's log when a
//! person opens it and kept nowhere: the conversation store keeps the last
//! days alone. Read the latest stretch first. Codex can repeat one turn ID
//! across many stretches, with the cursor at the first identified row.
use super::{
    replay::{Reading, Stretch},
    turn_start_before,
};
use crate::{
    compressed,
    conversation_feed::{Fact, Kind},
    session_breakdown::Family,
    source_db, AgentHudCore, LogHead,
};
use serde_json::{json, Value};
use std::path::Path;

/// How much of a log one stretch covers, and the most it grows to while no
/// turn starts in it.
const SPAN: u64 = 2 * 1024 * 1024;
const MOST: u64 = 32 * 1024 * 1024;
/// The messages one stretch of a database's session covers.
const ROWS: u64 = 400;

/// Where a stretch ends: a session's log by its place among its segments,
/// and the byte, or the message, before which to read.
fn cursor(text: &str) -> Option<(usize, u64)> {
    let (part, end) = text.split_once(':')?;
    Some((part.parse().ok()?, end.parse().ok()?))
}

impl AgentHudCore {
    /// What was said in the session `id` before the cursor `before`, or last
    /// in it: `facts`, as `conversation_feed` has them, words alone, and the
    /// cursor of what came before them. `text` says why there is none:
    /// `gone` once its agent took the log away, `unread` for an agent whose
    /// conversations Agent HUD does not read. Null for a session nobody
    /// knows.
    pub(crate) fn session_transcript(&mut self, params: &Value) -> Result<Value, String> {
        let id = params["id"].as_str().ok_or("Session ID is required")?;
        let source = params["source"].as_str();
        self.ensure_usage_projection();
        let projection = self.usage_projection.as_ref().expect("just prepared");
        let logs = self.selected();
        let found = logs.iter().copied().find(|head| {
            head.id == id
                && source.is_none_or(|source| head.source == source)
                && projection.counts_as_session(head)
        });
        let Some(head) = found else {
            return Ok(Value::Null);
        };
        // Each segment of a session Codex split across rollouts, earliest
        // first.
        let family = Family::new(&logs);
        let parts = family.own(head).into_iter().filter(|log| !log.gone);
        let parts = parts.collect::<Vec<&LogHead>>();
        let Some(last) = parts.len().checked_sub(1) else {
            return Ok(json!({"text":"gone","facts":[]}));
        };
        let (part, end) = params["before"]
            .as_str()
            .and_then(cursor)
            .filter(|(part, _)| *part <= last)
            .unwrap_or((last, u64::MAX));
        let log = parts[part];
        let selected = self.reads.listing.conversation_path(
            log.origin_path.as_deref().unwrap_or(&log.path),
            &log.source,
            log.cwd.as_deref(),
        );
        let path = selected.as_ref();
        use agent_hud_agents::transcript::{items, native::Source};
        let read = match items::for_path(&log.source, path).native.source {
            Source::Database(read) => database(path, end, &log.source, &log.id, Some(log), read),
            Source::Lines if source_db::accepts(path, &log.source) => {
                return Ok(json!({"text":"unread","facts":[]}))
            }
            Source::Lines => file(path, end, &log.source, Some(log)),
        };
        let Ok(stretch) = read else {
            // Taken away, or held by its program, since the last pass.
            let text = if path.exists() { "unread" } else { "gone" };
            return Ok(json!({"text":text,"facts":[]}));
        };
        let before = match stretch.first {
            Some(at) => Some(format!("{part}:{at}")),
            None => part
                .checked_sub(1)
                .map(|part| format!("{part}:{}", parts[part].offset)),
        };
        let mut facts = stretch.facts;
        facts.retain(|fact| !matches!(fact, Fact::Item(item) if item.kind != Kind::Text));
        Ok(json!({"text":"here","facts":facts,"before":before}))
    }
}

/// The last stretch of `path` before `to`; its `first` is where the one
/// before it ends, None at the log's start.
pub(super) fn file(
    path: &Path,
    to: u64,
    source: &str,
    log: Option<&LogHead>,
) -> Result<Stretch, String> {
    let length = if compressed::is_archive(path) {
        compressed::text_length(path).unwrap_or_else(|| log.map_or(to, |head| head.offset))
    } else {
        path.metadata().map_err(|e| e.to_string())?.len()
    };
    let to = to.min(length);
    let mut span = SPAN;
    loop {
        let from = to.saturating_sub(span);
        // Codex repeats the turn ID throughout a rollout. Start at the first
        // identified row in this window and leave the prefix for the next
        // page instead of searching up to 128 MiB for every 2 MiB of text.
        // Compressed logs also have to be read forwards.
        let start = match from {
            0 => Some(0),
            _ if source == "codex" || compressed::is_archive(path) => None,
            _ => turn_start_before(source, path, from),
        };
        let mut reading = Reading::default();
        reading.read(source, path, start, from, to)?;
        let mut stretch = reading.end(log);
        if start == Some(0) {
            stretch.first = None;
            return Ok(stretch);
        }
        // Older rollouts may only name the turn at its start. Recover it
        // once if even the widest window has words but no turn marker.
        if source == "codex"
            && span >= MOST
            && stretch.first.is_none()
            && !compressed::is_archive(path)
            && stretch
                .facts
                .iter()
                .any(|f| matches!(f, Fact::Item(item) if item.kind == Kind::Text))
        {
            if let Some(at) = turn_start_before(source, path, from) {
                let mut reading = Reading::default();
                reading.read(source, path, Some(at), from, to)?;
                stretch = reading.end(log);
            }
        }
        if stretch.first.is_some() || span >= MOST {
            stretch.first = stretch.first.or(Some(from));
            return Ok(stretch);
        }
        span *= 4;
    }
}

/// The same of a session whose messages are rows of ZCode's database.
pub(super) fn database(
    path: &Path,
    to: u64,
    source: &str,
    session: &str,
    log: Option<&LogHead>,
    read: agent_hud_agents::transcript::native::ReadRows,
) -> Result<Stretch, String> {
    let from = to.saturating_sub(ROWS);
    let read = read(
        path,
        session,
        (to != u64::MAX).then_some(from),
        ROWS as usize,
    )?;
    let mut reading = Reading::default();
    for (place, value) in read.lines.iter().filter(|(place, _)| *place < to) {
        reading.line(source, value, *place);
    }
    let mut stretch = reading.end(log);
    stretch.first = read
        .earlier
        .then(|| stretch.first.unwrap_or(from))
        .filter(|at| *at > 0);
    Ok(stretch)
}

#[cfg(test)]
mod tests;
