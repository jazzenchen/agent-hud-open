//! Native conversation reads have their own cursor. Only session locations
//! cross the backend lock. No usage checkpoint or parser version is a cursor.
use super::{replay::Reading, turn_start_before};
use crate::{
    compressed,
    conversation_feed::{Batch, Fact, Sink},
    source_db, AgentHudCore,
};
use agent_hud_agents::transcript::{items, native::Source};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::SystemTime,
};

const TAIL: u64 = 2 * 1024 * 1024;
const WEEK: i64 = 7 * 86_400_000;
#[derive(Clone)]
pub struct Location {
    pub source: String,
    pub session: String,
    pub path: PathBuf,
    updated: i64,
    end: Option<(String, Option<String>)>,
}

impl AgentHudCore {
    /// The directory, including logs indexed before this launch. Opening or
    /// following a conversation never waits for a usage rebuild to finish.
    pub fn conversation_sources(&self) -> Vec<Location> {
        let since = chrono::Utc::now().timestamp_millis() - WEEK;
        self.logs
            .values()
            .filter_map(|log| {
                if log.gone
                    || log.live.is_internal
                    || log.id.is_empty()
                    || log.source == "codex-index"
                {
                    return None;
                }
                let updated = crate::metering::date_ms(&log.updated)?;
                if updated < since {
                    return None;
                }
                let path = log.origin_path.as_ref().unwrap_or(&log.path);
                if matches!(items::of(&log.source).native.source, Source::Lines)
                    && source_db::accepts(path, &log.source)
                {
                    return None;
                }
                let end = log
                    .live
                    .turns
                    .back()
                    .filter(|t| !t.running)
                    .and_then(|t| Some((t.id.clone()?, t.outcome.clone())));
                Some(Location {
                    source: log.source.clone(),
                    session: log.id.clone(),
                    path: path.clone(),
                    updated,
                    end,
                })
            })
            .collect()
    }
}

#[derive(Clone, Default)]
struct Cursor {
    position: u64,
    stamp: Option<(u64, Option<SystemTime>)>,
    reading: Reading,
    ended: Option<(String, Option<String>)>,
}
type Key = (String, String, PathBuf);
#[derive(Default)]
pub struct Feed {
    cursors: HashMap<Key, Cursor>,
}

impl Feed {
    /// The sync consumer asks for recent turns. A failed delivery leaves
    /// the previous cursor intact. Older pages are read only on demand.
    pub fn poll(&mut self, mut sources: Vec<Location>, sink: &Sink) {
        sources.sort_by_key(|log| std::cmp::Reverse(log.updated));
        let mut seen = HashSet::new();
        let mut spent = 0;
        for log in sources {
            let key = (log.source.clone(), log.session.clone(), log.path.clone());
            if !seen.insert(key.clone()) || spent >= 8 * 1024 * 1024 {
                continue;
            }
            let old = self.cursors.get(&key);
            match log.next(old) {
                Ok(Some((next, facts, bytes))) => {
                    spent += bytes;
                    if !facts.is_empty() {
                        let batch = Batch {
                            source: log.source,
                            session: log.session,
                            path: log.path,
                            end_offset: next.position,
                            facts,
                        };
                        if let Err(e) = sink.deliver(batch) {
                            eprintln!("Conversation delivery: {e}");
                            continue;
                        }
                    }
                    self.cursors.insert(key, next);
                }
                Ok(None) => {}
                Err(e) => eprintln!("Conversation read ({}): {e}", log.source),
            }
        }
        self.cursors.retain(|k, _| seen.contains(k));
    }
}

impl Location {
    fn next(&self, prior: Option<&Cursor>) -> Result<Option<(Cursor, Vec<Fact>, u64)>, String> {
        let path = &self.path;
        let Ok(meta) = path.metadata() else {
            return Ok(None);
        };
        let mut stamp = (meta.len(), meta.modified().ok());
        let provider = &items::of(&self.source).native;
        if matches!(provider.source, Source::Database(_)) {
            // SQLite writes can be in WAL while the main file stays unchanged.
            let mut wal = path.as_os_str().to_os_string();
            wal.push("-wal");
            if let Ok(w) = std::fs::metadata(wal) {
                stamp.0 += w.len();
                stamp.1 = stamp.1.max(w.modified().ok());
            }
        }
        if prior.is_some_and(|c| c.stamp == Some(stamp) && c.ended == self.end) {
            return Ok(None);
        }
        let mut next = prior.cloned().unwrap_or_default();
        let bytes = match provider.source {
            Source::Database(read) => {
                let rows = read(path, &self.session, None, 400)?;
                next.reading = Reading::default();
                for (place, line) in &rows.lines {
                    next.reading.line(&self.source, line, *place)
                }
                next.position = rows.next;
                TAIL
            }
            Source::Lines => {
                let archive = compressed::is_archive(path);
                let length = if archive {
                    compressed::text_length(path).unwrap_or(u64::MAX)
                } else {
                    meta.len()
                };
                if archive
                    && length > 16 * 1024 * 1024
                    && (length != u64::MAX || meta.len() > 16 * 1024 * 1024)
                {
                    return Ok(None);
                }
                let append =
                    prior.is_some_and(|c| c.stamp.is_some_and(|s| s.0 < meta.len())) && !archive;
                let changed = next.stamp != Some(stamp);
                if changed && !append {
                    next = Cursor::default();
                }
                let from = if append {
                    next.position
                } else if archive {
                    0
                } else {
                    length.saturating_sub(TAIL)
                };
                let start = if append || from == 0 {
                    Some(from)
                } else {
                    turn_start_before(&self.source, path, from)
                };
                if changed {
                    next.position = next.reading.read(&self.source, path, start, from, length)?;
                }
                if changed {
                    next.position.saturating_sub(start.unwrap_or(from))
                } else {
                    0
                }
            }
        };
        if self.end != next.ended {
            next.reading.finish(self.end.as_ref());
        }
        next.ended = self.end.clone();
        next.stamp = Some(stamp);
        let facts = next.reading.take();
        Ok(Some((next, facts, bytes)))
    }
}
