//! Alma's session database (`chat_threads.db`, Alma 0.4.1955).
//!
//! `chat_threads` names each conversation: its title, its model, the folder it
//! works in (`workspaces.path`) and the conversation it branched from.
//! `usage_records` holds one row per model call, with the tokens it spent and
//! the model that spent them; a conversation Alma put in its trash is listed in
//! `thread_trash`.
//!
//! A pass reads the calls after the last one read, each carrying its
//! conversation's name, folder, parent and last change. A conversation with no
//! call yet has no tokens and no row here; it appears with its first call.
use crate::sessions::There;
use crate::transcript::{
    metering, sql_column, sql_columns, sql_count, sql_model, sql_tables, sql_text,
};
use crate::{
    transcript::records::{Page, Record},
    Usage,
};
use rusqlite::{types::ValueRef, Connection};
use serde_json::{json, Value};

/// Calls read in one page.
const CALLS: i64 = 1000;
/// What Alma names a conversation before its first message.
const UNTITLED: &str = "New Chat";

pub fn read(db: &Connection, cursor: &Value) -> rusqlite::Result<Page> {
    let threads = sql_columns(db, "chat_threads")?;
    let usage = sql_columns(db, "usage_records")?;
    if !threads.contains("id")
        || !usage.contains("thread_id")
        || !usage.contains("message_id")
        || !usage.contains("input_tokens")
        || !usage.contains("output_tokens")
    {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let t = |key: &str| sql_column(&threads, "t", key, "NULL");
    let u = |key: &str| sql_column(&usage, "u", key, "NULL");
    let tables = sql_tables(db)?;
    // The folder a conversation works in, beside the database.
    let cwd = if threads.contains("workspace_id")
        && tables.contains("workspaces")
        && sql_columns(db, "workspaces")?.contains("path")
    {
        "(SELECT w.path FROM workspaces w WHERE w.id=t.workspace_id)"
    } else {
        "NULL"
    };
    // Alma keeps a trashed conversation's messages in `thread_trash`, so a
    // conversation listed there is archived rather than gone. It is looked up
    // by the call's own conversation, whether `chat_threads` keeps its row.
    let trash = if tables.contains("thread_trash") {
        sql_columns(db, "thread_trash")?
    } else {
        Default::default()
    };
    let trashed = |key: &str| {
        if trash.contains("thread_id") && trash.contains(key) {
            format!("(SELECT x.{key} FROM thread_trash x WHERE x.thread_id=u.thread_id)")
        } else {
            "NULL".into()
        }
    };
    let archived = if trash.contains("thread_id") {
        "EXISTS(SELECT 1 FROM thread_trash x WHERE x.thread_id=u.thread_id)"
    } else {
        "NULL"
    };
    let after = cursor["after"]
        .as_i64()
        .or_else(|| cursor.as_i64())
        .unwrap_or(0);
    let fields = [
        u("message_id"),
        u("thread_id"),
        u("model"),
        u("timestamp"),
        u("input_tokens"),
        u("output_tokens"),
        u("cached_input_tokens"),
        u("cache_write_input_tokens"),
        u("reasoning_tokens"),
        t("title"),
        cwd.to_owned(),
        t("parent_thread_id"),
        t("updated_at"),
        archived.to_owned(),
        t("model"),
        trashed("deleted_at"),
        trashed("title"),
        u("id"),
    ]
    .join(",");
    let mut statement = db.prepare(&format!(
        "SELECT u.rowid,{fields} FROM usage_records u \
         LEFT JOIN chat_threads t ON t.id=u.thread_id \
         WHERE u.rowid>?1 ORDER BY u.rowid LIMIT {CALLS}"
    ))?;
    let mut rows = statement.query([after])?;
    let mut records = Vec::new();
    let mut last = after;
    let mut seen = 0;
    while let Some(row) = rows.next()? {
        seen += 1;
        last = row.get(0)?;
        let Some(thread) = sql_text(row, 2) else {
            continue;
        };
        let Some(at) = sql_text(row, 4).and_then(|date| metering::date_ms(&date)) else {
            continue;
        };
        let read = sql_count(row, 7)?;
        let write = sql_count(row, 8)?;
        // Alma keeps the provider's own counts: `input_tokens` covers the
        // whole prompt, the cache reads and writes included, and
        // `output_tokens` covers the reasoning (OpenAI's usage), so each is
        // drawn out of the count that holds it.
        let reasoning = sql_count(row, 9)?;
        let usage = Usage {
            input: sql_count(row, 5)?
                .saturating_sub(read)
                .saturating_sub(write),
            output: sql_count(row, 6)?.saturating_sub(reasoning),
            read,
            write,
            reasoning,
        };
        let id = format!("alma:{thread}");
        // A call by its own row: one message may hold more than one call.
        let call = sql_text(row, 18)
            .or_else(|| sql_text(row, 1))
            .unwrap_or_else(|| format!("row-{last}"));
        records.push(Record {
            title: sql_text(row, 10)
                .or_else(|| sql_text(row, 17))
                .filter(|title| title != UNTITLED),
            title_fallback: None,
            cwd: sql_text(row, 11),
            model: sql_model(sql_text(row, 3).or_else(|| sql_text(row, 15))),
            key: format!("{id}:{call}"),
            at,
            usage,
            parent: sql_text(row, 12).map(|parent| format!("alma:{parent}")),
            there: match row.get_ref(14)? {
                ValueRef::Integer(0) => Some(There::Listed),
                ValueRef::Integer(_) => Some(There::Archived(
                    sql_text(row, 16).and_then(|date| metering::date_ms(&date)),
                )),
                _ => None,
            },
            updated: sql_text(row, 13).and_then(|date| metering::date_ms(&date)),
            duration_ms: None,
            id,
        });
    }
    Ok(Page {
        records,
        cursor: (seen == CALLS).then(|| json!({"after": last})),
        watermark: (seen < CALLS).then(|| json!({"after": last})),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE chat_threads (id TEXT PRIMARY KEY, title TEXT NOT NULL, model TEXT, metadata TEXT DEFAULT '{}', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, workspace_id TEXT, parent_thread_id TEXT);
             CREATE TABLE workspaces (id TEXT PRIMARY KEY, path TEXT NOT NULL, name TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
             CREATE TABLE thread_trash (thread_id TEXT PRIMARY KEY, title TEXT NOT NULL, deleted_at TEXT NOT NULL, payload TEXT NOT NULL);
             CREATE TABLE usage_records (id TEXT PRIMARY KEY, message_id TEXT NOT NULL, thread_id TEXT NOT NULL, model TEXT, provider_id TEXT, date TEXT NOT NULL, input_tokens INTEGER DEFAULT 0, output_tokens INTEGER DEFAULT 0, cached_input_tokens INTEGER DEFAULT 0, cache_write_input_tokens INTEGER DEFAULT 0, reasoning_tokens INTEGER DEFAULT 0, total_tokens INTEGER DEFAULT 0, timestamp TEXT NOT NULL, created_at TEXT NOT NULL);
             INSERT INTO workspaces VALUES ('w1','D:/code/site','site','2026-12-09T00:00:00.000Z','2026-12-09T00:00:00.000Z');
             INSERT INTO chat_threads VALUES ('t1','Weekly plan','zai-coding-plan:glm-5.3-flash','{}','2026-12-09T02:37:09.927Z','2026-12-09T02:51:13.368Z','w1',NULL);
             INSERT INTO chat_threads VALUES ('t2','New Chat',NULL,'{}','2026-12-10T12:10:20.938Z','2026-12-10T12:10:20.938Z','w1',NULL);
             INSERT INTO chat_threads VALUES ('t3','Old notes','openai:gpt-6','{}','2026-12-08T01:00:00.000Z','2026-12-08T02:00:00.000Z','w1','t1');
             INSERT INTO thread_trash VALUES ('t3','Old notes','2026-12-08T03:00:00.000Z','{}');
             INSERT INTO usage_records VALUES ('usage_1','m1','t1','zai-coding-plan:glm-5.3-flash','zai-coding-plan','2026-12-09',63234,470,62528,0,38,63704,'2026-12-09T02:48:55.685Z','2026-12-09T02:51:13.373Z');
             INSERT INTO usage_records VALUES ('usage_2','m2','t1','zai-coding-plan:glm-5.3-flash','zai-coding-plan','2026-12-09',1000,100,0,0,0,1100,'2026-12-09T02:49:55.685Z','2026-12-09T02:51:13.373Z');
             INSERT INTO usage_records VALUES ('usage_3','m3','t3','openai:gpt-6','openai','2026-12-08',200,20,0,0,0,220,'2026-12-08T01:30:00.000Z','2026-12-08T01:30:00.000Z');",
        )
        .unwrap();
        db
    }

    fn by_key<'a>(page: &'a Page, key: &str) -> &'a Record {
        page.records.iter().find(|r| r.key == key).unwrap()
    }

    #[test]
    fn a_call_carries_its_conversation_name_model_folder_and_tokens() {
        let page = read(&database(), &Value::Null).unwrap();
        let call = by_key(&page, "alma:t1:usage_1");
        assert_eq!(call.id, "alma:t1");
        assert_eq!(call.title.as_deref(), Some("Weekly plan"));
        assert_eq!(call.cwd.as_deref(), Some("D:/code/site"));
        assert_eq!(call.model, "zai-coding-plan:glm-5.3-flash");
        assert_eq!(call.at, 1_796_784_535_685);
        // The prompt's cache reads and the output's reasoning are counted
        // once, in their own fields.
        assert_eq!(call.usage.input, 63234 - 62528);
        assert_eq!(call.usage.read, 62528);
        assert_eq!(call.usage.output, 470 - 38);
        assert_eq!(call.usage.reasoning, 38);
        assert_eq!(call.usage.total(), 63704);
        assert_eq!(call.updated, Some(1_796_784_673_368));
        assert_eq!(call.there, Some(There::Listed));
        assert!(call.parent.is_none());
    }

    #[test]
    fn a_trashed_conversation_is_archived_and_keeps_its_parent() {
        let page = read(&database(), &Value::Null).unwrap();
        let call = by_key(&page, "alma:t3:usage_3");
        assert_eq!(call.there, Some(There::Archived(Some(1_796_698_800_000))));
        assert_eq!(call.parent.as_deref(), Some("alma:t1"));
        assert_eq!(call.title.as_deref(), Some("Old notes"));
        assert_eq!(call.model, "openai:gpt-6");
    }

    #[test]
    fn a_conversation_in_the_trash_without_its_row_is_archived() {
        let db = database();
        db.execute_batch(
            "DELETE FROM chat_threads WHERE id='t3';
             INSERT INTO thread_trash VALUES ('t4','Gone notes','2026-12-08T03:00:00.000Z','{}');
             INSERT INTO usage_records VALUES ('usage_5','m5','t4','openai:gpt-6','openai','2026-12-08',10,1,0,0,0,11,'2026-12-08T01:40:00.000Z','2026-12-08T01:40:00.000Z');",
        )
        .unwrap();
        let page = read(&db, &Value::Null).unwrap();
        for (thread, title) in [("alma:t3", "Old notes"), ("alma:t4", "Gone notes")] {
            let call = page.records.iter().find(|r| r.id == thread).unwrap();
            assert_eq!(
                call.there,
                Some(There::Archived(Some(1_796_698_800_000))),
                "{thread}"
            );
            assert_eq!(call.title.as_deref(), Some(title), "{thread}");
        }
    }

    #[test]
    fn two_calls_of_one_message_count_apart() {
        let db = database();
        db.execute_batch("INSERT INTO usage_records VALUES ('usage_2b','m2','t1','zai-coding-plan:glm-5.3-flash','zai-coding-plan','2026-12-09',1200,80,0,0,0,1280,'2026-12-09T02:50:05.000Z','2026-12-09T02:51:13.373Z');")
            .unwrap();
        let page = read(&db, &Value::Null).unwrap();
        let keys = page
            .records
            .iter()
            .filter(|r| r.id == "alma:t1")
            .map(|r| r.key.as_str())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(keys.len(), 3, "{keys:?}");
    }

    #[test]
    fn a_conversation_without_a_name_is_left_unnamed() {
        let db = database();
        db.execute_batch("INSERT INTO usage_records VALUES ('usage_4','m4','t2','openai:gpt-6','openai','2026-12-10',10,1,0,0,0,11,'2026-12-10T12:11:00.000Z','2026-12-10T12:11:00.000Z');")
            .unwrap();
        let page = read(&db, &Value::Null).unwrap();
        assert!(by_key(&page, "alma:t2:usage_4").title.is_none());
    }

    #[test]
    fn a_page_of_calls_continues_where_it_stopped() {
        let db = database();
        let mut sql = String::new();
        for n in 0..CALLS {
            sql.push_str(&format!(
                "INSERT INTO usage_records VALUES ('usage_x{n}','mx{n}','t1','openai:gpt-6','openai','2026-12-09',10,1,0,0,0,11,'2026-12-09T03:00:00.000Z','2026-12-09T03:00:00.000Z');"
            ));
        }
        db.execute_batch(&sql).unwrap();
        let first = read(&db, &Value::Null).unwrap();
        assert!(first.records.iter().any(|r| r.key == "alma:t3:usage_3"));
        let cursor = first.cursor.unwrap();
        assert_eq!(cursor["after"], CALLS);
        assert!(first.watermark.is_none());
        // The three calls after the thousandth: the fixture's own are behind.
        let second = read(&db, &cursor).unwrap();
        assert!(second.cursor.is_none());
        assert_eq!(second.records.len(), 3);
        assert!(second
            .records
            .iter()
            .any(|r| r.key == format!("alma:t1:usage_x{}", CALLS - 1)));
    }

    #[test]
    fn a_database_without_its_tables_is_not_almas() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE chat_threads (title TEXT);")
            .unwrap();
        assert!(read(&db, &Value::Null).is_err());
        let other = Connection::open_in_memory().unwrap();
        other
            .execute_batch("CREATE TABLE usage_records (thread_id TEXT, message_id TEXT);")
            .unwrap();
        assert!(read(&other, &Value::Null).is_err());
    }
}
