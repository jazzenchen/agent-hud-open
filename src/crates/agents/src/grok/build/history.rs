//! Follow the active root only. Previous blobs can contain superseded edits,
//! model context and internal messages. One database position is one turn,
//! including all visible assistant steps and the current run's outcome.
use super::{native, Items};
use crate::{protobuf::fields, sqlite::ReadOnlyDatabase};
use rusqlite::{Connection, OptionalExtension, Result as SqlResult};
use serde_json::{json, Value};
use std::path::Path;

pub(super) static ITEMS: Items = Items {
    native: native::Provider {
        source: native::Source::Database(read),
        ..super::ITEMS.native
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
    if let Some(root) = manifest["latestRootBlobIdHex"].as_str() {
        let data = blob(&tx, root)?;
        let (prefix, bytes) = data.split_first_chunk::<4>().ok_or_else(invalid)?;
        let len = u32::from_le_bytes(*prefix) as usize;
        let index: Value =
            serde_json::from_slice(bytes.get(..len).ok_or_else(invalid)?).map_err(|_| invalid())?;
        if let (Some(base), Some(end)) = (index["turns"][0].as_u64(), index["turns"][1].as_u64()) {
            let last = index["lastTurn"].as_str().filter(|s| !s.is_empty());
            if end != base || last.is_some() {
                return turns(&tx, base, end, last, from, limit);
            }
        }
    }
    // Before the host recorded turn references it kept only model messages.
    let head = manifest["listHeads"]["prompt"]
        .as_u64()
        .ok_or_else(invalid)?;
    let (start, mut page) = page(head, from, limit);
    let mut query = tx.prepare(
        "SELECT p.key, b.value FROM cursorDiskKV p
         JOIN cursorDiskKV b ON b.key='agentKv:blob:' || lower(hex(p.value))
         WHERE p.key >= ?1 AND p.key < ?2 ORDER BY p.key",
    )?;
    let key = |pos| format!("agentHost:prompt:{pos:012}");
    let mut results = query.query([key(start), key(page.next)])?;
    while let Some(row) = results.next()? {
        let key: String = row.get(0)?;
        let pos = key
            .strip_prefix("agentHost:prompt:")
            .and_then(|s| s.parse().ok())
            .ok_or_else(invalid)?;
        let data = row.get_ref(1)?.as_blob().map_err(|_| invalid())?;
        if let Some(line) = serde_json::from_slice::<Value>(data).ok().and_then(message) {
            page.lines.push((pos, line));
        }
    }
    Ok(page)
}

/// The root indexes sealed turns by a half-open range of list positions.
/// Its trailing, mutable turn has not been appended to that list yet.
fn turns(
    db: &Connection,
    base: u64,
    end: u64,
    last: Option<&str>,
    from: Option<u64>,
    limit: usize,
) -> SqlResult<native::Rows> {
    let invalid = rusqlite::Error::InvalidQuery;
    let count = end.checked_sub(base).ok_or(invalid)?;
    let head = count
        .checked_add(u64::from(last.is_some()))
        .ok_or(rusqlite::Error::InvalidQuery)?;
    let (start, mut page) = page(head, from, limit);
    let mut get = db.prepare(
        "SELECT b.value FROM cursorDiskKV p JOIN cursorDiskKV b
         ON b.key='agentKv:blob:' || lower(hex(p.value)) WHERE p.key=?1",
    )?;
    for pos in start..page.next {
        let data = if pos == count {
            blob(db, last.ok_or(rusqlite::Error::InvalidQuery)?)?
        } else {
            get.query_row([format!("agentHost:turns:{:012}", base + pos)], |row| {
                row.get(0)
            })?
        };
        if let Some(line) = turn(db, &data)? {
            page.lines.push((pos, line));
        }
    }
    Ok(page)
}

fn page(head: u64, from: Option<u64>, limit: usize) -> (u64, native::Rows) {
    let start = from
        .unwrap_or_else(|| head.saturating_sub(limit as u64))
        .min(head);
    let next = head.min(start.saturating_add(limit as u64));
    (
        start,
        native::Rows {
            lines: Vec::new(),
            next,
            complete: next == head,
            earlier: start > 0,
        },
    )
}

fn blob(db: &Connection, hex: &str) -> SqlResult<Vec<u8>> {
    db.query_row(
        "SELECT value FROM cursorDiskKV WHERE key='agentKv:blob:' || ?1",
        [hex],
        |r| r.get(0),
    )
}

// ConversationTurnStructure wraps AgentConversationTurnStructure (1).
// The last turn is mutable and lives in the root until the next prompt.
fn turn(db: &Connection, data: &[u8]) -> SqlResult<Option<Value>> {
    let invalid = |_| rusqlite::Error::InvalidQuery;
    let mut user = None;
    let mut steps = Vec::new();
    let mut request = None;
    let mut run = None;
    let mut status = 0;
    let mut started = None;
    let mut finished = None;
    fields(data, |outer| {
        if outer.number != 1 {
            return Ok(());
        }
        fields(outer.bytes()?, |f| {
            match f.number {
                1 => user = Some(f.bytes()?),
                2 => steps.push(f.bytes()?),
                3 => request = f.string()?,
                17 => fields(f.bytes()?, |r| {
                    match r.number {
                        1 => run = r.string()?,
                        2 => status = r.integer()?,
                        3 => started = Some(r.counter()?),
                        4 => finished = Some(r.counter()?),
                        _ => (),
                    }
                    Ok(())
                })?,
                _ => (),
            }
            Ok(())
        })
    })
    .map_err(invalid)?;
    // A resumed run has its own id. This is the id carried by stop hooks.
    let (Some(id), Some(user)) = (run.or(request), user) else {
        return Ok(None);
    };
    let mut messages = Vec::new();
    if let Some(prompt) = user_message(db, user, &id, &mut started)? {
        messages.push(prompt);
    }
    replies(db, steps, &id, &mut messages)?;
    let outcome = match status {
        2 => Some("completed"),
        3 => Some("failed"),
        4 => Some("interrupted"),
        _ => None,
    };
    Ok(Some(
        json!({"turnId":id,"timestamp":started,"turnMessages":messages,"outcome":outcome,"finishedAtMs":finished}),
    ))
}

fn user_message(
    db: &Connection,
    user: &[u8],
    id: &str,
    started: &mut Option<u64>,
) -> SqlResult<Option<Value>> {
    let prompt: Vec<u8> = db
        .prepare_cached(
            "SELECT value FROM cursorDiskKV WHERE key='agentKv:blob:' || lower(hex(?1))",
        )?
        .query_row([user], |r| r.get(0))?;
    let mut words = None;
    let mut sent = None;
    let mut simulated = false;
    fields(&prompt, |f| {
        match f.number {
            1 => words = f.string()?,
            2 => sent = f.string()?,
            5 => simulated = f.integer()? != 0,
            25 => *started = Some(f.counter()?),
            _ => (),
        }
        Ok(())
    })
    .map_err(|_| rusqlite::Error::InvalidQuery)?;
    Ok(words.filter(|_| !simulated).map(|text| {
        json!({
            "role":"user","content":text,"id":sent.as_deref().unwrap_or(id),"timestamp":started
        })
    }))
}

fn replies(
    db: &Connection,
    steps: Vec<&[u8]>,
    id: &str,
    messages: &mut Vec<Value>,
) -> SqlResult<()> {
    // Only ConversationStep.assistant_message (1). Skip tool calls and private
    // thinking before copying their payloads out of the database.
    let mut query = db.prepare_cached(
        "SELECT value FROM cursorDiskKV
        WHERE key='agentKv:blob:' || lower(hex(?1)) AND substr(value,1,1)=x'0a'",
    )?;
    for (i, step) in steps.into_iter().enumerate() {
        let Some(data) = query
            .query_row([step], |row| row.get::<_, Vec<u8>>(0))
            .optional()?
        else {
            continue;
        };
        let mut text = None;
        let mut at = None;
        let mut reply = None;
        fields(&data, |outer| {
            if outer.number != 1 {
                return Ok(());
            }
            fields(outer.bytes()?, |f| {
                match f.number {
                    1 => text = f.string()?,
                    2 => at = Some(f.counter()?),
                    4 => reply = f.string()?,
                    _ => (),
                }
                Ok(())
            })
        })
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
        if let Some(text) = text {
            messages.push(json!({"role":"assistant","content":text,
                "id":reply.unwrap_or_else(||format!("{id}:{i}")),"timestamp":at}));
        }
    }
    Ok(())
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
