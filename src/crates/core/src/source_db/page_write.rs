//! Writing a page read from a client's database to the ledger in one
//! transaction: its sessions, their mappings and the file's cursor. A session
//! the page left as the ledger holds it is not written again, and the meter
//! view reads again only the sessions that were.
use crate::{
    checkpoints::{self, LogHead},
    metering, AgentHudCore, Log,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

impl AgentHudCore {
    /// Writes a page's session logs and the file's cursor log
    /// (`checkpoint`), marks the logs they superseded gone and maps each
    /// session to its log, in one transaction; then caches the logs.
    ///
    /// `stored` is each session log as the ledger held it before the page. A
    /// client that touches its database without adding to it (Antigravity
    /// rewrites the write-ahead logs of every conversation it holds open,
    /// every few seconds) gives the same sessions again: those keep their
    /// rows, so only the file's cursor is written. The logs written here are
    /// put in memory as they are and named to the meter view, which reads them
    /// again alone, as a log file's are (`scan`); a log that reaches the
    /// ledger another way still drops the view (`sync_holding`).
    pub(super) fn write_database_page(
        &mut self,
        logs: HashMap<PathBuf, Log>,
        stored: HashMap<PathBuf, String>,
        checkpoint: Log,
        reset_contributions: HashSet<PathBuf>,
        superseded: HashSet<PathBuf>,
        mappings: Vec<(String, String, PathBuf, Option<String>)>,
        budget: &mut u64,
    ) -> Result<(), String> {
        let mut encoded = Vec::new();
        for (_, log) in logs {
            let head = LogHead::from_log(&log);
            let payload = serde_json::to_string(&log)
                .map_err(|_| "Could not encode a client session checkpoint")?;
            let bytes = payload.len();
            *budget = budget.saturating_sub(bytes as u64);
            encoded.push((log, head, payload, bytes));
        }
        let physical_head = LogHead::from_log(&checkpoint);
        let parent_payload =
            serde_json::to_string(&checkpoint).map_err(|_| "Could not encode a database cursor")?;
        let parent_bytes = parent_payload.len();
        encoded.push((checkpoint, physical_head, parent_payload, parent_bytes));

        let now_ms = self.next_timestamp_ms();
        let db = self
            .database
            .as_mut()
            .ok_or("Usage ledger is unavailable")?;
        let transaction = db
            .transaction()
            .map_err(|_| "Could not begin client database ingestion")?;

        // The file's cursor is last and always written: it holds the stamp
        // the next pass compares the file with.
        let cursor = encoded.len() - 1;
        let mut written = vec![false; encoded.len()];
        for (index, (log, head, payload, _)) in encoded.iter().enumerate() {
            let log_path = log.path.to_string_lossy();
            let reset = reset_contributions.contains(&log.path);
            if reset {
                metering::reset(&transaction, &log_path)
                    .map_err(|_| "Could not reset superseded fallback usage")?;
            }
            let counted = metering::write(
                &transaction,
                &log_path,
                &log.source,
                &log.meter_events.values().cloned().collect::<Vec<_>>(),
            )
            .map_err(|_| "Could not write client usage ledger")?;
            if index != cursor && !reset && !counted && stored.get(&log.path) == Some(payload) {
                continue;
            }
            written[index] = true;
            let head =
                serde_json::to_string(head).map_err(|_| "Could not encode client session head")?;
            checkpoints::upsert_log(&transaction, log_path.as_ref(), payload, &head, now_ms)
                .map_err(|_| "Could not write client source cursor")?;
        }

        for old_path in &superseded {
            if let Some(mut old_head) = self.logs.get(old_path).cloned() {
                old_head.gone = true;
                let encoded_head = serde_json::to_string(&old_head)
                    .map_err(|_| "Could not encode superseded session head")?;
                checkpoints::update_head(
                    &transaction,
                    old_path.to_string_lossy().as_ref(),
                    &encoded_head,
                    now_ms,
                )
                .map_err(|_| "Could not mark superseded session head")?;
                self.parser_cache.remove(old_path);
            }
        }

        // A session keeps its mapping's row while it maps to the same log
        // and that log was not written: its parent is the log's.
        let mut moved = Vec::new();
        for (source, session_id, canonical_path, parent_id) in &mappings {
            let key = (source.clone(), session_id.clone());
            let moves = self.session_map.get(&key) != Some(canonical_path);
            let log_written = encoded
                .iter()
                .zip(&written)
                .any(|((log, ..), written)| *written && &log.path == canonical_path);
            if !moves && !log_written {
                continue;
            }
            if moves {
                moved.push((key, canonical_path.clone()));
            }
            checkpoints::upsert_session_mapping(
                &transaction,
                source,
                session_id,
                canonical_path.to_string_lossy().as_ref(),
                parent_id.as_deref(),
                now_ms,
            )
            .map_err(|_| "Could not write session mapping")?;
        }

        transaction
            .commit()
            .map_err(|_| "Could not commit client database page")?;

        if self.indexing_run.is_some() && !encoded[cursor].1.has_watermark {
            // Prefer a session actually committed in this page. Some pages
            // only advance the database cursor and have no session title.
            let index = (0..cursor).rev().find(|&i| written[i]).unwrap_or(cursor);
            self.reads.recent_input = Some(encoded[index].0.path.clone());
        }
        let mut held = Vec::new();
        for (index, (mut log, mut head, _, bytes)) in encoded.into_iter().enumerate() {
            if written[index] {
                let path = log.path.to_string_lossy().into_owned();
                // Turn text lives only in memory, as in `sync_holding`.
                let earlier = self.logs.get(&log.path);
                if let Some(earlier) = earlier {
                    head.keep_words(earlier);
                }
                // The file's cursor holds no usage and is in no list: read
                // again with nothing new, it leaves the totals, the counts
                // and the order of the sessions as they are.
                let same_cursor = index == cursor
                    && earlier.is_some_and(|earlier| {
                        earlier.updated == head.updated && earlier.gone == head.gone
                    });
                self.logs.insert(log.path.clone(), head);
                if !same_cursor {
                    self.usage_projection = None;
                }
                if index != cursor {
                    // The meter view reads this session's calls again alone.
                    self.meters.changes.insert(path.clone());
                }
                held.push(path);
            }
            log.meter_events.clear();
            self.parser_cache.insert(log, bytes);
        }
        // The mappings of the logs held are not read back either.
        for (key, path) in moved {
            // Another log now speaks for the session.
            self.session_map.insert(key, path);
            self.usage_projection = None;
        }
        self.sync_holding(&held.iter().map(String::as_str).collect::<Vec<_>>())
    }
}
