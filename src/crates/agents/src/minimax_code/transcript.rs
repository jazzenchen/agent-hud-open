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
    let (mut records, last, more_usage) = read_usage(db, cursor["after"].as_i64().unwrap_or(0))?;
    let (metadata_after, more_metadata) = if cursor["metadataDone"] == true {
        (String::new(), false)
    } else {
        read_metadata(
            db,
            cursor["metadataAfter"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            &mut records,
        )?
    };
    if more_usage || more_metadata {
        Ok(Page {
            records,
            cursor: Some(json!({
                "after": last,
                "metadataAfter": metadata_after,
                "metadataDone": !more_metadata,
            })),
            watermark: None,
        })
    } else {
        // Only usage survives between completed scans. Scan metadata again
        // on the next database change, even when no calls were added.
        Ok(Page {
            records,
            cursor: None,
            watermark: Some(json!({"after": last})),
        })
    }
}

fn read_usage(db: &Connection, mut last: i64) -> rusqlite::Result<(Vec<Record>, i64, bool)> {
    let mut statement = db.prepare(
        "SELECT u.id,u.session_id,u.model,u.ts,u.input_tokens,u.output_tokens,
                u.cache_read_tokens,u.cache_write_tokens,u.reasoning_tokens
           FROM local_runtime_token_usage u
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
            title: None,
            title_fallback: None,
            cwd: None,
            model: sql_model(sql_text(row, 2)),
            key: last.to_string(),
            at,
            usage,
            parent: None,
            there: None,
            updated: None,
            duration_ms: None,
        });
    }
    Ok((records, last, count == PAGE_SIZE))
}

fn read_metadata(
    db: &Connection,
    mut after: String,
    records: &mut Vec<Record>,
) -> rusqlite::Result<(String, bool)> {
    let mut statement = db.prepare(
        "SELECT session_id,title,workspace_dir,updated_at_ms,created_at_ms
           FROM local_runtime_sessions
          WHERE session_id>?1 ORDER BY session_id LIMIT ?2",
    )?;
    let mut rows = statement.query((&after, PAGE_SIZE))?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        count += 1;
        after = row.get(0)?;
        let Some(at) = sql_time(row, 3, false).or_else(|| sql_time(row, 4, false)) else {
            continue;
        };
        records.push(Record {
            id: format!("minimax-code:{after}"),
            title: sql_text(row, 1),
            title_fallback: None,
            cwd: sql_text(row, 2),
            model: "Unknown".into(),
            key: "header".into(),
            at,
            usage: Usage::default(),
            parent: None,
            there: None,
            updated: None,
            duration_ms: None,
        });
    }
    Ok((after, count == PAGE_SIZE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimax_code_paginates_metadata_without_advancing_usage() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE local_runtime_sessions (
                session_id TEXT PRIMARY KEY, title TEXT, workspace_dir TEXT,
                updated_at_ms INTEGER, created_at_ms INTEGER
             );
             CREATE TABLE local_runtime_token_usage (
                id INTEGER PRIMARY KEY, session_id TEXT, model TEXT, ts INTEGER,
                input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER,
                cache_write_tokens INTEGER, reasoning_tokens INTEGER
             );
             WITH RECURSIVE ids(i) AS (
                SELECT 0 UNION ALL SELECT i+1 FROM ids WHERE i<1000
             )
             INSERT INTO local_runtime_sessions
                SELECT printf('s%04d', i), 'Session', '/repo', 1, 1 FROM ids;",
        )
        .unwrap();

        let first = read(&db, &json!({"after": 7})).unwrap();
        assert_eq!(first.records.len(), 1000);
        assert!(first.records.iter().all(|record| record.usage.total() == 0));
        let second = read(&db, &first.cursor.unwrap()).unwrap();
        assert_eq!(second.records.len(), 1);
        assert_eq!(second.records[0].id, "minimax-code:s1000");
        assert!(second.cursor.is_none());
        let watermark = second.watermark.unwrap();
        assert_eq!(watermark, json!({"after": 7}));
        let next_scan = read(&db, &watermark).unwrap();
        assert_eq!(next_scan.records[0].id, "minimax-code:s0000");
    }
}
