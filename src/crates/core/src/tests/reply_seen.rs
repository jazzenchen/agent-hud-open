//! Whether the person saw a session's latest reply in its own app
//! (`replySeen`): what each app's record says, against the session's own
//! latest turn, and that a change there renders without unsettling the lists.
use super::*;
use crate::reply_seen::ReplySeen;
use std::time::{Duration, SystemTime};

const THREAD: &str = "019b2c1e-0000-7000-8000-000000000001";
const TURN: &str = "019b2c1e-2000-7000-8000-000000000002";

/// Moves a file's time on, so that a rewrite of the same size within the
/// clock's tick still reads as a change.
fn touched(path: &Path, seconds: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    let later = SystemTime::now() + Duration::from_secs(seconds);
    file.set_modified(later).unwrap();
}

fn row_of(source: &str, id: &str, turn: Option<&str>, ended: Option<i64>) -> Value {
    json!({"source": source, "id": id,
           "liveFacts": {"turnId": turn, "endedAt": ended.map(crate::iso)}})
}

fn seen_in(snapshot: &Value, id: &str) -> Option<Value> {
    let sessions = snapshot["sessions"].as_array().unwrap();
    let row = sessions.iter().find(|row| row["id"] == id).unwrap();
    row.get("replySeen").cloned()
}

/// A Codex home whose database keeps a receipt for `THREAD`.
fn codex_receipts(home: &Path, first_unread: Option<&str>) -> PathBuf {
    let database = home.join("state_5.sqlite");
    let db = Connection::open(&database).unwrap();
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS thread_read_receipts (thread_id TEXT PRIMARY KEY NOT NULL, \
         first_unread_turn TEXT, revision TEXT NOT NULL, last_published_turn TEXT)",
    )
    .unwrap();
    db.execute(
        "INSERT OR REPLACE INTO thread_read_receipts VALUES (?1, ?2, '1', ?3)",
        rusqlite::params![THREAD, first_unread, TURN],
    )
    .unwrap();
    drop(db);
    database
}

#[test]
fn the_claude_app_saw_a_reply_when_its_tab_came_to_the_front_after_it() {
    let seen = ReplySeen::default();
    let id = "66666666-6666-4666-8666-666666666666";
    let focused = HashMap::from([(id.to_owned(), 2_000)]);
    let row = |ended| row_of("claude", id, Some("t"), ended);
    assert_eq!(seen.of(&row(Some(1_000)), &focused), Some(true));
    assert_eq!(seen.of(&row(Some(2_000)), &focused), Some(true));
    assert_eq!(seen.of(&row(Some(3_000)), &focused), Some(false));
    // A turn that has not ended has no reply to see.
    assert_eq!(seen.of(&row(None), &focused), None);
    // Nor does the app say anything of a session it has no one tab of.
    assert_eq!(seen.of(&row(Some(1_000)), &HashMap::new()), None);
    let other = row_of("gemini", id, Some("t"), Some(1_000));
    assert_eq!(seen.of(&other, &focused), None);
}

#[test]
fn antigravity_saw_a_reply_when_its_app_was_looked_at_since() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join(".gemini/antigravity");
    let annotations = folder.join("annotations");
    fs::create_dir_all(&annotations).unwrap();
    let log = folder.join("conversations/c1.db");
    let annotation = annotations.join("c1.pbtxt");
    let ended = 1_797_389_614_000;
    let mut row = row_of("antigravity", "antigravity:c1", None, Some(ended));
    row["logPath"] = json!(log);
    let rows = [&row];
    let mut seen = ReplySeen::default();
    // No annotation, or one of the command line's: a title alone.
    assert!(!seen.refresh(&rows, &[], &HashMap::new()));
    assert_eq!(seen.of(&row, &HashMap::new()), None);
    fs::write(&annotation, r#"title:"x""#).unwrap();
    assert!(!seen.refresh(&rows, &[], &HashMap::new()));
    assert_eq!(seen.of(&row, &HashMap::new()), None);
    // Looked at before the turn ended.
    let before = r#"title:"x" last_user_view_time:{seconds:1797389600 nanos:5000000}"#;
    fs::write(&annotation, before).unwrap();
    touched(&annotation, 1);
    assert!(seen.refresh(&rows, &[], &HashMap::new()));
    assert_eq!(seen.of(&row, &HashMap::new()), Some(false));
    let revision = seen.revision();
    // And again after it, spaced as the app writes it too.
    let after = r#"title:"x" last_user_view_time:{seconds:1797389700  nanos:5000000}"#;
    fs::write(&annotation, after).unwrap();
    touched(&annotation, 2);
    assert!(seen.refresh(&rows, &[], &HashMap::new()));
    assert_eq!(seen.of(&row, &HashMap::new()), Some(true));
    assert_ne!(seen.revision(), revision);
    // Nothing changed: nothing is read, and no answer moves.
    assert!(!seen.refresh(&rows, &[], &HashMap::new()));
}

#[test]
fn codex_saw_a_reply_by_its_read_receipt_for_that_turn() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join(".codex");
    fs::create_dir_all(&home).unwrap();
    let homes = [home.clone()];
    let row = row_of("codex", THREAD, Some(TURN), Some(1_000));
    let rows = [&row];
    let mut seen = ReplySeen::default();
    // A Codex without the receipts.
    assert!(!seen.refresh(&rows, &homes, &HashMap::new()));
    assert_eq!(seen.of(&row, &HashMap::new()), None);
    let database = codex_receipts(&home, None);
    assert!(seen.refresh(&rows, &homes, &HashMap::new()));
    assert_eq!(seen.of(&row, &HashMap::new()), Some(true));
    // Marked unread in Codex.
    codex_receipts(&home, Some(TURN));
    touched(&database, 1);
    assert!(seen.refresh(&rows, &homes, &HashMap::new()));
    assert_eq!(seen.of(&row, &HashMap::new()), Some(false));
    // A later turn than the receipt knows of says nothing yet.
    let later = row_of(
        "codex",
        THREAD,
        Some("019b2c1e-3000-7000-8000-000000000003"),
        Some(2_000),
    );
    assert_eq!(seen.of(&later, &HashMap::new()), None);
}

/// A Claude desktop session whose turn ended `ago` ms before now, open in
/// one tab of the app that came to the front at `focused`.
fn claude_desktop_session(home: &Path, id: &str, tab: &str, ended: i64, focused: i64) -> PathBuf {
    let root = home.join(".claude/projects/test");
    fs::create_dir_all(&root).unwrap();
    let at = crate::iso(ended);
    let lines = [
        json!({"sessionId": id, "entrypoint": "claude-desktop", "timestamp": at, "type": "user",
               "uuid": format!("u-{id}"), "message": {"role": "user", "content": "Check the clip"}}),
        json!({"sessionId": id, "entrypoint": "claude-desktop", "timestamp": at, "type": "assistant",
               "uuid": format!("a-{id}"),
               "message": {"id": format!("m-{id}"), "role": "assistant", "model": "claude-sonnet-4-6",
                           "stop_reason": "end_turn", "usage": {"input_tokens": 10, "output_tokens": 5},
                           "content": [{"type": "text", "text": "Done."}]}}),
    ];
    let text = lines
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    fs::write(root.join(format!("{id}.jsonl")), text).unwrap();
    let account = home.join("Library/Application Support/Claude/claude-code-sessions/org1/acct1");
    fs::create_dir_all(&account).unwrap();
    let file = account.join(format!("{tab}.json"));
    let meta = json!({"sessionId": tab, "cliSessionId": id, "isArchived": false, "lastFocusedAt": focused});
    fs::write(&file, meta.to_string()).unwrap();
    file
}

#[test]
fn bringing_a_claude_tab_to_the_front_renders_its_reply_seen_and_keeps_the_usage_projection() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let id = "77777777-7777-4777-8777-777777777777";
    let tab = "local_99999999-9999-4999-8999-999999999999";
    let ended = Utc::now().timestamp_millis() - 600_000;
    let file = claude_desktop_session(home, id, tab, ended, ended - 60_000);
    let mut backend = fixture(home);
    // Only the focus change below should invalidate the snapshot.
    let _stable = crate::starters::TEST_CHANGES.read().unwrap();
    crate::snapshot::PINNED_CLOCK.set(Some(ended + 600_000));
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    assert_eq!(seen_in(&snapshot, id), Some(json!(false)));
    let changes_only = json!({"changesOnly": true});
    let unchanged = backend.request("request_snapshot", changes_only.clone());
    assert_eq!(unchanged.unwrap(), json!({"unchanged": true}));
    // The person opens the session in the app after its reply.
    let meta = json!({"sessionId": tab, "cliSessionId": id, "isArchived": false,
                      "lastFocusedAt": ended + 60_000});
    fs::write(&file, meta.to_string()).unwrap();
    touched(&file, 1);
    assert!(backend.look(), "a pass is due");
    assert!(
        backend.usage_projection.is_some(),
        "no list changed, so the usage projection stands"
    );
    // Even a request that does not collect renders it.
    let snapshot = backend.request("request_snapshot", changes_only).unwrap();
    assert_eq!(seen_in(&snapshot, id), Some(json!(true)));
}

#[test]
fn a_codex_session_carries_its_receipt_and_one_without_carries_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let root = home.join(".codex/sessions/2026/12/16");
    fs::create_dir_all(&root).unwrap();
    let t = Utc::now().timestamp_millis() - 600_000;
    let rollout = |thread: &str, turn: &str| {
        let lines = [
            json!({"timestamp":iso(t),"type":"session_meta","payload":{"id":thread,"timestamp":iso(t),"cwd":"/w/repo","source":"cli","originator":"codex_cli_rs"}}),
            json!({"timestamp":iso(t),"type":"turn_context","payload":{"model":"gpt-5.5","turn_id":turn}}),
            json!({"timestamp":iso(t + 100),"type":"event_msg","payload":{"type":"task_started","turn_id":turn}}),
            json!({"timestamp":iso(t + 2_000),"type":"event_msg","payload":{"type":"task_complete","turn_id":turn,"last_agent_message":"Done."}}),
        ];
        let text = lines
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        fs::write(root.join(format!("rollout-a-{thread}.jsonl")), text).unwrap();
    };
    let other = "019b2c1e-0000-7000-8000-000000000009";
    rollout(THREAD, TURN);
    rollout(other, "019b2c1e-2000-7000-8000-000000000009");
    let database = codex_receipts(&home.join(".codex"), None);
    let mut backend = fixture(home);
    // The first snapshot lists the sessions; the next look reads their
    // receipts.
    backend.request("snapshot", json!({})).unwrap();
    assert!(backend.look());
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    assert_eq!(seen_in(&snapshot, THREAD), Some(json!(true)));
    assert_eq!(seen_in(&snapshot, other), None, "no receipt: not known");
    codex_receipts(&home.join(".codex"), Some(TURN));
    touched(&database, 1);
    assert!(backend.look());
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    assert_eq!(seen_in(&snapshot, THREAD), Some(json!(false)));
}
