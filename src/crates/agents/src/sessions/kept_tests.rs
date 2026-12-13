use super::*;
use rusqlite::Connection;
use serde_json::json;

impl Kept {
    fn named(&self, agent: &str, id: &str) -> Option<There> {
        Some(self.of(agent)?.named.get(id)?.there)
    }
}

fn database(file: &Path, sql: &str) -> Connection {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let database = Connection::open(file).unwrap();
    database.execute_batch(sql).unwrap();
    database
}

/// Hermes marks a session's row and nothing else, so it shows though its
/// log, the same database, has nothing new to read.
#[test]
fn hermes_says_in_its_row_and_by_profile() {
    let temp = tempfile::tempdir().unwrap();
    let table = "CREATE TABLE sessions(id TEXT, archived INTEGER NOT NULL DEFAULT 0);
        INSERT INTO sessions(id) VALUES('a'),('b');";
    let own = database(&temp.path().join("state.db"), table);
    let work = database(&temp.path().join("profiles/work/state.db"), table);
    let old = temp.path().join("profiles/old/state.db");
    database(&old, "CREATE TABLE sessions(id TEXT)");
    let roots = [(temp.path().to_path_buf(), "hermes")];
    let mut lists = Kept::default();
    assert!(!lists.refresh(&roots), "none is archived");
    own.pragma_update(None, "journal_mode", "WAL").unwrap();
    lists.refresh(&roots);
    own.execute("UPDATE sessions SET archived=1 WHERE id='a'", [])
        .unwrap();
    work.execute("UPDATE sessions SET archived=1 WHERE id='b'", [])
        .unwrap();
    assert!(
        lists.refresh(&roots),
        "also what is in the log beside it alone"
    );
    assert!(!lists.refresh(&roots), "nothing changed since");
    let there = |lists: &Kept, id: &str| lists.named("hermes", id);
    assert_eq!(there(&lists, "hermes:a"), Some(There::Archived(None)));
    assert_eq!(there(&lists, "hermes:b"), None, "its log says");
    assert_eq!(there(&lists, "hermes:work:b"), Some(There::Archived(None)));
    own.execute("UPDATE sessions SET archived=0", []).unwrap();
    assert!(lists.refresh(&roots));
    assert_eq!(there(&lists, "hermes:a"), None, "restored");
}

#[test]
fn the_qoder_app_and_workbuddy_tell_archived_from_deleted() {
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().join("app/main.sqlite");
    database(
        &app,
        "CREATE TABLE chat_sessions(session_id TEXT, archived INTEGER, archived_at TIMESTAMP, deleted_at TIMESTAMP);
        INSERT INTO chat_sessions VALUES('a',0,NULL,NULL),('b',1,7,NULL),('c',1,7,9);",
    );
    database(
        &temp.path().join("workbuddy.db"),
        "CREATE TABLE sessions(id TEXT, status TEXT, deleted_at INTEGER);
        INSERT INTO sessions VALUES('a','completed',NULL),('b','archived',NULL),('c','completed',9);",
    );
    let mut lists = Kept::default();
    lists.set_places(vec![(app, "qoder")]);
    let roots = [
        (temp.path().join("projects"), "workbuddy"),
        (temp.path().join("qoder/projects"), "qoder"),
    ];
    assert!(lists.refresh(&roots));
    for (agent, at) in [("qoder", Some(7)), ("workbuddy", None)] {
        let there = |id: &str| lists.named(agent, &format!("{agent}:{id}"));
        assert_eq!(there("a"), None, "{agent}: its log says");
        assert_eq!(there("b"), Some(There::Archived(at)), "{agent}");
        assert_eq!(there("c"), Some(There::Deleted), "{agent}");
    }
}

/// As its source has it: a file until 2026.8, then a database, which counts
/// alone once it is there.
#[test]
fn openclaw_says_in_its_store() {
    let temp = tempfile::tempdir().unwrap();
    let agent = temp.path().join("agents/main");
    fs::create_dir_all(agent.join("sessions")).unwrap();
    let store = json!({
        "agent:main:main":{"sessionId":"a","updatedAt":1},
        "agent:main:x":{"sessionId":"b","updatedAt":1,"archivedAt":7},
    });
    fs::write(agent.join("sessions/sessions.json"), store.to_string()).unwrap();
    let roots = [(temp.path().join("agents"), "openclaw")];
    let mut lists = Kept::default();
    assert!(lists.refresh(&roots));
    let there = |lists: &Kept, id: &str| lists.named("openclaw", &format!("openclaw:{id}"));
    assert_eq!(there(&lists, "a"), None);
    assert_eq!(there(&lists, "b"), Some(There::Archived(Some(7))));
    database(
        &agent.join("agent/openclaw-agent.sqlite"),
        "CREATE TABLE session_nodes(session_key TEXT, current_session_id TEXT, archived_at INTEGER);
        INSERT INTO session_nodes VALUES('agent:main:main','a',8),('agent:main:x','b',NULL);",
    );
    assert!(lists.refresh(&roots));
    assert_eq!(there(&lists, "a"), Some(There::Archived(Some(8))));
    assert_eq!(there(&lists, "b"), None, "restored since");
}

/// A database that cannot be read now keeps what it said, and is asked again.
#[test]
fn what_cannot_be_read_now_is_kept_as_it_was() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("workbuddy.db");
    let sql = "CREATE TABLE sessions(id TEXT, status TEXT, deleted_at INTEGER);
        INSERT INTO sessions VALUES('b','archived',NULL);";
    drop(database(&file, sql));
    let roots = [(temp.path().join("projects"), "workbuddy")];
    let mut lists = Kept::default();
    assert!(lists.refresh(&roots));
    fs::write(&file, "no database").unwrap();
    assert!(!lists.refresh(&roots));
    let there = || lists.named("workbuddy", "workbuddy:b");
    assert_eq!(there(), Some(There::Archived(None)));
    fs::remove_file(&file).unwrap();
    assert!(lists.refresh(&roots));
    assert_eq!(lists.named("workbuddy", "workbuddy:b"), None);
}
