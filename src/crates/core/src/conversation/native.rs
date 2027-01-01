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
};

mod history;
pub use history::History;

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
                let path =
                    self.reads
                        .listing
                        .conversation_path(path, &log.source, log.cwd.as_deref());
                if matches!(
                    items::for_path(&log.source, &path).native.source,
                    Source::Lines
                ) && source_db::accepts(&path, &log.source)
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
                    path: path.into_owned(),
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
    stamp: Option<agent_hud_agents::transcript::native::Stamp>,
    reading: Reading,
    ended: Option<(String, Option<String>)>,
    earlier: Option<u64>,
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
                Ok(Some((mut next, facts, bytes))) => {
                    spent += bytes;
                    let history = next.earlier.take().map(|before| History {
                        source: log.source.clone(),
                        session: log.session.clone(),
                        path: log.path.clone(),
                        before,
                    });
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
                    if let Some(cursor) = history {
                        sink.history(cursor);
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
        let provider = &items::for_path(&self.source, path).native;
        let Some(stamp) = provider.stamp(path) else {
            return Ok(None);
        };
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
                if prior.is_none() {
                    next.earlier = Some(if rows.earlier {
                        rows.lines.first().map_or(0, |(index, _)| *index)
                    } else {
                        0
                    });
                }
                TAIL
            }
            Source::Lines => {
                let archive = compressed::is_archive(path);
                let length = if archive {
                    compressed::text_length(path).unwrap_or(u64::MAX)
                } else {
                    stamp.0
                };
                if archive
                    && length > 16 * 1024 * 1024
                    && (length != u64::MAX || stamp.0 > 16 * 1024 * 1024)
                {
                    return Ok(None);
                }
                let append =
                    prior.is_some_and(|c| c.stamp.is_some_and(|s| s.0 < stamp.0)) && !archive;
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
                    if !append {
                        next.earlier = Some(start.or(next.reading.first).unwrap_or(from));
                    }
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
