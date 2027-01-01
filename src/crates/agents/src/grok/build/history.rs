//! Host-native sessions without an exported transcript. Follow only the
//! ordered prompt references in the current manifest. The other blobs can
//! include stale revisions, internal instructions and unrelated context.
use super::{native, Items};
use crate::sqlite::ReadOnlyDatabase;
use serde_json::{json, Value};
use std::path::Path;

pub(super) static ITEMS: Items = Items {
    native: native::Provider {
        source: native::Source::Database(read),
        ..native::LINES
    },
    read: super::ITEMS.read,
};

fn read(path: &Path, id: &str, from: Option<u64>, limit: usize) -> Result<native::Rows, String> {
    rows(path, id, from, limit).map_err(|e| e.to_string())
}

fn rows(path: &Path, id: &str, from: Option<u64>, limit: usize) -> rusqlite::Result<native::Rows> {
    let mut db = ReadOnlyDatabase::open(path)?;
    let tx = db.connection.transaction()?;
    let manifest: String = tx.query_row(
        "SELECT value FROM ItemTable WHERE key='agentHost:sessionManifest'",
        [],
        |row| row.get(0),
    )?;
    let invalid = || rusqlite::Error::InvalidQuery;
    let manifest: Value = serde_json::from_str(&manifest).map_err(|_| invalid())?;
    if manifest["sessionId"] != id.strip_prefix("cursor:").unwrap_or(id) {
        return Err(invalid());
    }
    let head = manifest["listHeads"]["prompt"]
        .as_u64()
        .ok_or_else(invalid)?;
    let start = from
        .unwrap_or_else(|| head.saturating_sub(limit as u64))
        .min(head);
    let next = head.min(start.saturating_add(limit as u64));
    let mut query = tx.prepare(
        "SELECT p.key, b.value FROM cursorDiskKV p
         JOIN cursorDiskKV b ON b.key='agentKv:blob:' || lower(hex(p.value))
         WHERE p.key >= ?1 AND p.key < ?2 ORDER BY p.key",
    )?;
    let key = |pos| format!("agentHost:prompt:{pos:012}");
    let mut results = query.query([key(start), key(next)])?;
    let mut lines = Vec::new();
    while let Some(row) = results.next()? {
        let key: String = row.get(0)?;
        let pos = key
            .strip_prefix("agentHost:prompt:")
            .and_then(|s| s.parse().ok())
            .ok_or_else(invalid)?;
        let data = row.get_ref(1)?.as_blob().map_err(|_| invalid())?;
        if let Some(line) = serde_json::from_slice::<Value>(data).ok().and_then(message) {
            lines.push((pos, line));
        }
    }
    Ok(native::Rows {
        lines,
        next,
        complete: next == head,
        earlier: start > 0,
    })
}

fn message(value: Value) -> Option<Value> {
    let role = value["role"].as_str()?;
    let mut content = Vec::new();
    for part in value["content"].as_array()? {
        if part["type"] != "text" {
            continue;
        }
        let Some(text) = part["text"].as_str() else {
            continue;
        };
        let text = match role {
            // The host adds a timestamp, context and message address around
            // the original words. Only the query is written by the user.
            "user" => {
                let Some((_, body)) = text.split_once("<user_query>") else {
                    continue;
                };
                let Some((query, _)) = body.rsplit_once("</user_query>") else {
                    continue;
                };
                query.trim_matches('\n')
            }
            "assistant" => text,
            _ => return None,
        };
        content.push(json!({"type": "text", "text": text}));
    }
    (!content.is_empty()).then(|| json!({"role":role, "message":{"content":content}}))
}
