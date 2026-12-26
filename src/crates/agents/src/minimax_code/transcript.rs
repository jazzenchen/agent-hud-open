//! MiniMax Code v2 records one row per call in its runtime SQLite store.
//! Input, output, cache and reasoning columns are already disjoint.
//! Read only the local usage ledger and session metadata, never message bodies.
use crate::transcript::{
    records::{Page, Record},
    sql_count, sql_model, sql_text, sql_time,
};
use crate::Usage;
use rusqlite::Connection;
use serde_json::{json, Value};

const PAGE_SIZE: i64 = 1000;

pub fn read(db: &Connection, cursor: &Value) -> rusqlite::Result<Page> {
    let mut last = cursor["after"].as_i64().unwrap_or(0);
    let mut statement = db.prepare(
        "SELECT u.id,u.session_id,u.model,u.ts,u.input_tokens,u.output_tokens,
                u.cache_read_tokens,u.cache_write_tokens,u.reasoning_tokens,
                s.title,s.workspace_dir,s.updated_at_ms
           FROM local_runtime_token_usage u
           LEFT JOIN local_runtime_sessions s ON s.session_id=u.session_id
          WHERE u.id>?1 ORDER BY u.id LIMIT ?2",
    )?;
    let mut rows = statement.query([last, PAGE_SIZE])?;
    let (mut records, mut count) = (Vec::new(), 0);
    while let Some(row) = rows.next()? {
        count += 1;
        last = row.get(0)?;
        let (Some(session), Some(at)) = (sql_text(row, 1), sql_time(row, 3, false)) else {
            continue;
        };
        let usage = Usage {
            input: sql_count(row, 4)?,
            output: sql_count(row, 5)?,
            read: sql_count(row, 6)?,
            write: sql_count(row, 7)?,
            reasoning: sql_count(row, 8)?,
        };
        records.push(Record {
            id: format!("minimax-code:{session}"),
            title: sql_text(row, 9),
            title_fallback: None,
            cwd: sql_text(row, 10),
            model: sql_model(sql_text(row, 2)),
            key: last.to_string(),
            at,
            usage,
            parent: None,
            there: None,
            updated: sql_time(row, 11, false),
            duration_ms: None,
        });
    }
    let next = json!({"after": last});
    Ok(if count == PAGE_SIZE {
        Page {
            records,
            cursor: Some(next),
            watermark: None,
        }
    } else {
        Page {
            records,
            cursor: None,
            watermark: Some(next),
        }
    })
}
