//! Incremental database and batch session ingestion.
//! Every file tracks an incremental cursor/watermark; sessions resolve through
//! `session_mapping`, and all SQLite writes stamp `updated_at_ms`.
use crate::{source_batches, AgentHudCore};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

mod account_sessions;
mod page_write;
mod read_start;
mod scan;

pub(crate) fn virtual_path(path: &Path, id: &str) -> PathBuf {
    use std::fmt::Write;
    let mut key = String::new();
    for byte in id.as_bytes() {
        let _ = write!(key, "{byte:02x}");
    }
    PathBuf::from(format!("{}#hud-session-{key}", path.to_string_lossy()))
}

/// Account-backed virtual logs are written by HUD, not found in a physical
/// listing; a reconciled scan must never treat their origins as removed files.
pub(crate) fn account_origin(origin: &Path) -> bool {
    origin == Path::new("/account/cursor") || origin == Path::new("/account/trae-cn")
}

/// The client of OpenCode's database `source` is: OpenCode or a fork.
fn opencode(source: &str) -> Option<&'static agent_hud_agents::opencode::Store> {
    agent_hud_agents::opencode::store(source)
}

/// Whether `path` is one of the JSON message files OpenCode kept before its
/// database.
fn opencode_legacy(path: &Path, source: &str) -> bool {
    opencode(source).is_some_and(|store| store.legacy)
        && agent_hud_agents::opencode::legacy::accepts(path)
}

pub(crate) fn accepts(path: &Path, source: &str) -> bool {
    if opencode_legacy(path, source)
        || agent_hud_agents::cline::transcript::accepts(path, source)
        || source_batches::accepts(path, source)
        || (source == "grok-bot" && agent_hud_agents::grok::bot::accepts(path))
        || (source == "droid" && agent_hud_agents::droid::transcript::accepts(path))
    {
        return true;
    }
    let name = path.file_name().unwrap_or_default();
    match source {
        "hermes" => name == "state.db",
        "antigravity" => {
            path.extension().is_some_and(|e| e == "db") && name != "conversation_summaries.db"
        }
        "zcode" => name == "db.sqlite",
        "devin" | "goose" => name == "sessions.db",
        "gemini" => name == "ChatInfo2.store",
        "alma" => name == "chat_threads.db",
        _ if opencode(source).is_some_and(|store| name == store.database) => true,
        // Cursor's session headers, and the turn log its `stop` hook keeps.
        "cursor" => {
            name == "state.vscdb"
                || agent_hud_agents::grok::build::accepts(path)
                || agent_hud_agents::hooks::turn_log::accepts(path)
        }
        "copilot" => agent_hud_agents::copilot::store::accepts(path),
        "qoder-cn" => agent_hud_agents::qoder::legacy::accepts(path),
        _ => false,
    }
}

/// Of the files `accepts` takes, whether `path` is a SQLite database, read
/// through a connection of its own, rather than a file read whole or line by
/// line.
pub(crate) fn is_sqlite(path: &Path, source: &str) -> bool {
    !(source_batches::accepts(path, source)
        || (source == "cursor" && agent_hud_agents::grok::build::accepts(path))
        || source == "grok-bot"
        || source == "droid"
        || opencode_legacy(path, source)
        || agent_hud_agents::hooks::turn_log::accepts(path)
        || agent_hud_agents::cline::transcript::accepts(path, source))
}

pub(crate) fn reader_version(path: &Path, source: &str) -> u16 {
    if opencode(source)
        .is_some_and(|store| path.file_name().is_some_and(|name| name == store.database))
    {
        2
    } else if source == "hermes" {
        // 2: calls carry the route their billing provider names.
        2
    } else if source == "antigravity" && accepts(path, source) {
        // Only its databases use v2 for trajectory_metadata_blob. JSONL
        // checkpoints use the ordinary line reader, including after restart.
        2
    } else if source == "cursor" && is_sqlite(path, source) {
        // 2: backfill older session headers without replaying the turn logs.
        2
    } else if source == "openclaw" {
        // 2: a deleted session is told from an archived one.
        // 3: the conversation before a reset is no archived session.
        3
    } else if source == "zcode" {
        // 2: a deleted session is told from an archived one.
        // 3: backfill older session headers, including sessions without calls.
        3
    } else {
        1
    }
}

impl AgentHudCore {
    fn resolve_session_path(
        &self,
        source: &str,
        session_id: &str,
        origin_path: &Path,
        superseded: &mut HashSet<PathBuf>,
    ) -> Option<PathBuf> {
        let map_key = (source.to_owned(), session_id.to_owned());
        if let Some(store) = opencode(source) {
            let is_db = origin_path.file_name().is_some_and(|n| n == store.database);
            let vpath = virtual_path(origin_path, session_id);
            if let Some(existing) = self.session_map.get(&map_key) {
                if !is_db
                    && existing
                        .to_string_lossy()
                        .contains(&format!("{}#hud-session-", store.database))
                    && self.logs.get(existing).is_some_and(|h| !h.gone)
                {
                    return None;
                }
                if is_db && existing != &vpath {
                    superseded.insert(existing.clone());
                }
            }
            return Some(vpath);
        }
        if let Some(existing) = self.session_map.get(&map_key) {
            if self.logs.contains_key(existing) {
                return Some(existing.clone());
            }
        }
        if let Some(head) = self
            .logs
            .values()
            .find(|h| h.source == source && h.id == session_id && !h.gone)
        {
            return Some(head.path.clone());
        }
        Some(virtual_path(origin_path, session_id))
    }
}

#[cfg(test)]
mod droid_tests;
#[cfg(test)]
mod grok_tests;
#[cfg(test)]
mod tests;
