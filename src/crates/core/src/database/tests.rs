use super::*;

#[test]
fn a_large_write_leaves_the_wal_file_small_after_a_checkpoint() {
    let directory = tempfile::tempdir().unwrap();
    let (db, ..) = open(directory.path()).unwrap();
    let big = "x".repeat(32 * 1024 * 1024);
    db.execute(
        "INSERT INTO ingestion_meta(key,value) VALUES('big',?1)",
        [&big],
    )
    .unwrap();
    // The automatic checkpoint after each commit merges the big write;
    // the next writes restart the WAL from the beginning.
    for value in ["1", "2"] {
        db.execute(
            "INSERT OR REPLACE INTO ingestion_meta(key,value) VALUES('small',?1)",
            [value],
        )
        .unwrap();
    }
    let wal = fs::metadata(directory.path().join("ingestion.sqlite-wal"))
        .unwrap()
        .len();
    assert!(wal <= 16 * 1024 * 1024, "WAL file kept {wal} bytes");
}

#[test]
fn turn_text_earlier_builds_kept_leaves_the_checkpoints_once() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE ingestion_logs(path TEXT PRIMARY KEY,payload TEXT NOT NULL,head TEXT,updated_at_ms INTEGER NOT NULL DEFAULT 0)")
        .unwrap();
    let live = r#"{"live":{"turns":[{"id":"t1","observed":1,"running":false,"message":"All green."}],"final_answer":"All green.","activity":{"desktop_ask":{"id":"c1","kind":"next_step","question":"Commit it?","recap":"Done.","options":[{"label":"Commit"}],"at":1,"offset":42}}}}"#;
    db.execute("INSERT INTO ingestion_logs(path,payload,head) VALUES('a',?1,?1),('b','{\"live\":{}}',NULL)", [live])
        .unwrap();
    schema(&db).unwrap();
    let (payload, head): (String, String) = db
        .query_row(
            "SELECT payload,head FROM ingestion_logs WHERE path='a'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    for stored in [&payload, &head] {
        let value: serde_json::Value = serde_json::from_str(stored).unwrap();
        assert_eq!(
            value["live"]["turns"][0],
            serde_json::json!({"id":"t1","observed":1,"running":false})
        );
        assert_eq!(value["live"]["final_answer"], serde_json::Value::Null);
        assert_eq!(
            value["live"]["activity"]["desktop_ask"],
            serde_json::json!({"id":"c1","kind":"next_step","at":1,"offset":42})
        );
    }
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 3);
}

#[test]
fn the_dashboards_cursor_and_grok_bot_usage_leaves_once() {
    let db = Connection::open_in_memory().unwrap();
    schema(&db).unwrap();
    db.execute_batch("PRAGMA user_version=1").unwrap();
    let log = |path: &str, source: &str| {
        db.execute(
            "INSERT INTO ingestion_logs(path,payload,head) VALUES(?1,'{}',?2)",
            [path, &format!(r#"{{"source":"{source}"}}"#)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO usage_meter_event(contribution,event_key,source,model,at_ms,input,output,cache_read,cache_write,reasoning) VALUES(?1,'k',?2,'m',1,1,1,0,0,0)",
            [path, source],
        )
        .unwrap();
        db.execute(
            "INSERT INTO usage_meter_mark(contribution,at_ms,kind) VALUES(?1,1,0)",
            [path],
        )
        .unwrap();
        db.execute(
            "INSERT INTO session_mapping(source,session_id,canonical_path) VALUES(?1,?2,?2)",
            [source, path],
        )
        .unwrap();
    };
    log("/account/cursor#hud-session-61", "cursor");
    log("/bot/roster.blob#hud-session-62", "grok-bot");
    log("/bot/roster.blob", "grok-bot");
    log("/claude/s.jsonl", "claude");
    db.execute(
        "INSERT INTO ingestion_logs(path,payload,head) VALUES('/odd','not json',NULL)",
        [],
    )
    .unwrap();
    schema(&db).unwrap();
    let count = |sql: &str| -> i64 { db.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(
        count("SELECT count(*) FROM ingestion_logs"),
        2,
        "the Claude log and the unreadable one stay"
    );
    assert_eq!(count("SELECT count(*) FROM usage_meter_event"), 1);
    assert_eq!(count("SELECT count(*) FROM usage_meter_mark"), 1);
    assert_eq!(count("SELECT count(*) FROM session_mapping"), 1);
    assert_eq!(count("PRAGMA user_version"), 3);

    // A later Cursor turn stays: the cleanup runs once.
    log("/data/clients/cursor/turns-2026-10.jsonl", "cursor");
    schema(&db).unwrap();
    assert_eq!(count("SELECT count(*) FROM usage_meter_event"), 2);
}

#[test]
fn a_damaged_ledger_is_deleted_and_rebuilt() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("data");
    fs::create_dir_all(&directory).unwrap();
    let mut garbage = b"SQLite format 3\0".to_vec();
    garbage.extend(std::iter::repeat_n(0xA5u8, 8192));
    fs::write(directory.join("ingestion.sqlite"), &garbage).unwrap();
    let (database, logs, _, _) = open(&directory).expect("a fresh ledger replaces it");
    assert!(logs.is_empty());
    let check: String = database
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(check, "ok");
    let names: Vec<String> = fs::read_dir(&directory)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names
            .iter()
            .all(|name| name.starts_with("ingestion.sqlite") && !name.contains("damaged")),
        "no copy of the damaged file is kept: {names:?}"
    );
}

#[test]
fn a_ledger_that_fails_for_another_reason_is_left_alone() {
    let temp = tempfile::tempdir().unwrap();
    // A folder where the file should be: not damage, so nothing is deleted.
    fs::create_dir_all(temp.path().join("ingestion.sqlite")).unwrap();
    assert!(open(temp.path()).is_err());
    assert!(temp.path().join("ingestion.sqlite").is_dir());
}

#[test]
fn proto_identity_migrates_to_partial_indexes_used_by_all_queries() {
    let db = Connection::open_in_memory().unwrap();
    schema(&db).unwrap();
    // Simulate a user_version=2 database carrying the earlier full indexes.
    db.execute_batch(
        "DROP INDEX source_proto_message;
         DROP INDEX source_proto_execution;
         DROP INDEX source_proto_label;
         DROP INDEX source_proto_response;
         CREATE INDEX source_proto_message ON source_proto_identity(path, generation, kind, message);
         CREATE INDEX source_proto_execution ON source_proto_identity(path, generation, kind, execution);
         CREATE INDEX source_proto_label ON source_proto_identity(path, generation, kind, label);
         CREATE INDEX source_proto_response ON source_proto_identity(path, generation, kind, response);
         PRAGMA user_version=2;",
    )
    .unwrap();

    schema(&db).unwrap();
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 3);

    for (name, expected_predicate) in [
        ("source_proto_message", "WHERE message IS NOT NULL"),
        ("source_proto_execution", "WHERE execution IS NOT NULL"),
        (
            "source_proto_label",
            "WHERE kind=0 AND label IS NOT NULL AND model IS NOT NULL",
        ),
        (
            "source_proto_response",
            "WHERE kind=0 AND response IS NOT NULL",
        ),
    ] {
        let ddl: String = db
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='index' AND name=?1",
                [name],
                |row| row.get(0),
            )
            .unwrap();
        assert!(
            ddl.contains(expected_predicate),
            "{name} missing partial predicate: {ddl}"
        );
    }

    let plan = |sql: &str| -> String {
        let mut stmt = db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        stmt.query_map(params!["p", "g", "v"], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
            .join(" | ")
    };

    for (sql, expected) in [
        (
            "SELECT count(*) FROM source_proto_identity WHERE path=?1 AND generation=?2 AND kind=0 AND message=?3 AND message IS NOT NULL",
            "COVERING INDEX source_proto_message",
        ),
        (
            "SELECT at_ms,execution FROM source_proto_identity WHERE path=?1 AND generation=?2 AND kind=1 AND execution=?3 AND execution IS NOT NULL LIMIT 2",
            "source_proto_execution",
        ),
        (
            "SELECT min(idx) FROM source_proto_identity WHERE path=?1 AND generation=?2 AND kind=0 AND response=?3 AND response IS NOT NULL",
            "COVERING INDEX source_proto_response",
        ),
        (
            "SELECT DISTINCT model FROM source_proto_identity WHERE path=?1 AND generation=?2 AND kind=0 AND label=?3 AND label IS NOT NULL AND model IS NOT NULL LIMIT 2",
            "COVERING INDEX source_proto_label",
        ),
    ] {
        let got = plan(sql);
        assert!(
            got.contains(expected),
            "expected `{expected}` in plan for `{sql}`, got: `{got}`"
        );
    }
}

#[test]
fn deleting_a_log_also_clears_its_staging_rows() {
    let db = Connection::open_in_memory().unwrap();
    schema(&db).unwrap();
    for path in ["logs/old.db", "logs/keep.db"] {
        checkpoints::upsert_log(&db, path, "{}", "{}", 1).unwrap();
        staging::upsert_proto_identity(
            &db,
            path,
            "g1",
            0,
            1,
            Some("m1"),
            Some("e1"),
            Some(10),
            Some("l1"),
            Some("model-a"),
            Some("r1"),
        )
        .unwrap();
        staging::put_log_context(&db, path, "g1", "k", "key", 1, Some("v"), None).unwrap();
        staging::insert_log_record(
            &db, path, "g1", 1, "s1", "ev1", 10, 1, 1, 0, None, None, None, None,
        )
        .unwrap();
    }

    checkpoints::delete_log(&db, "logs/old.db").unwrap();
    for table in [
        "ingestion_logs",
        "source_proto_identity",
        "source_log_context",
        "source_log_record",
    ] {
        let old_count: i64 = db
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE path='logs/old.db'"),
                [],
                |row| row.get(0),
            )
            .unwrap();
        let keep_count: i64 = db
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE path='logs/keep.db'"),
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(old_count, 0, "{table} should remove deleted path");
        assert_eq!(keep_count, 1, "{table} should keep unrelated path");
    }
}
