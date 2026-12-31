use super::*;
use crate::{
    checkpoints::{self, LogHead},
    grok_cache as bot, metering, SourceRoot, Usage,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

fn core(root: &Path) -> AgentHudCore {
    AgentHudCore::new(
        vec![SourceRoot {
            path: root.join("opencode.db"),
            provider: "opencode",
        }],
        root.join("hud"),
    )
}

fn source(root: &Path) -> Connection {
    let db = Connection::open(root.join("opencode.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE session(id TEXT PRIMARY KEY,title TEXT,directory TEXT,time_archived INTEGER,parent_id TEXT);
         CREATE TABLE message(id TEXT PRIMARY KEY,session_id TEXT,data TEXT);
         INSERT INTO session VALUES('s','old title','/repo',NULL,NULL);",
    )
    .unwrap();
    db
}

fn message(input: u64, output: u64) -> String {
    json!({
        "role":"assistant",
        "time":{"created":1_792_470_000_000i64,"completed":1_792_470_001_000i64},
        "modelID":"gpt-5","providerID":"openai",
        "tokens":{"input":input,"output":output}
    })
    .to_string()
}

fn finish(core: &mut AgentHudCore, first: Value) -> Value {
    let mut snapshot = first;
    for _ in 0..10 {
        if core.reads.pending.is_empty() {
            return snapshot;
        }
        snapshot = core.request("snapshot", json!({})).unwrap();
    }
    panic!("OpenCode fixture did not finish indexing");
}

fn refresh(core: &mut AgentHudCore) -> Value {
    let first = core.request("refresh", json!({})).unwrap();
    finish(core, first)
}

#[test]
fn opencode_reloads_updated_messages_and_session_metadata() {
    let root = tempfile::tempdir().unwrap();
    let db = source(root.path());
    db.execute("INSERT INTO message VALUES('m','s',?1)", [message(10, 1)])
        .unwrap();
    let mut backend = core(root.path());
    assert_eq!(refresh(&mut backend)["totals"]["total"], 11);
    drop(backend);

    // The persisted cursor must also reread an UPDATE after an app restart.
    db.execute(
        "UPDATE message SET data=?1 WHERE id='m'",
        [message(100, 20)],
    )
    .unwrap();
    db.execute("UPDATE session SET title='new title' WHERE id='s'", [])
        .unwrap();
    let mut backend = core(root.path());
    let snapshot = refresh(&mut backend);
    assert_eq!(snapshot["totals"]["total"], 120);
    let sessions = backend.request("sessions", json!({"scope":"all"})).unwrap();
    assert_eq!(sessions["items"][0]["title"], "new title");
    let detail = backend
        .request("session_detail", json!({"id":"opencode:s"}))
        .unwrap();
    assert_eq!(detail["usage"]["total"], 120);
    assert_eq!(detail["calls"].as_array().unwrap().len(), 1);

    db.execute("UPDATE session SET time_archived=1 WHERE id='s'", [])
        .unwrap();
    assert_eq!(refresh(&mut backend)["totals"]["total"], 120);
    let sessions = backend.request("sessions", json!({"scope":"all"})).unwrap();
    assert_eq!(sessions["total"], 0);
}

#[test]
fn opencode_new_table_replaces_existing_legacy_events_for_its_sessions() {
    let root = tempfile::tempdir().unwrap();
    let db = source(root.path());
    db.execute_batch("INSERT INTO session VALUES('other','other','/other',NULL,NULL)")
        .unwrap();
    db.execute("INSERT INTO message VALUES('old','s',?1)", [message(10, 1)])
        .unwrap();
    db.execute(
        "INSERT INTO message VALUES('other','other',?1)",
        [message(6, 1)],
    )
    .unwrap();
    let mut backend = core(root.path());
    assert_eq!(refresh(&mut backend)["totals"]["total"], 18);

    // The new table names the same reply with a different ID. It owns s only;
    // the other session still belongs to message.
    db.execute_batch(
        "CREATE TABLE session_message(id TEXT PRIMARY KEY,session_id TEXT,type TEXT,data TEXT)",
    )
    .unwrap();
    db.execute(
        "INSERT INTO session_message VALUES('new','s','assistant',?1)",
        [message(10, 1)],
    )
    .unwrap();
    assert_eq!(refresh(&mut backend)["totals"]["total"], 18);
    let detail = backend
        .request("session_detail", json!({"id":"opencode:s"}))
        .unwrap();
    assert_eq!(detail["usage"]["total"], 11);
    assert_eq!(detail["calls"].as_array().unwrap().len(), 1);

    db.execute(
        "UPDATE session_message SET data=?1 WHERE id='new'",
        [message(100, 20)],
    )
    .unwrap();
    assert_eq!(refresh(&mut backend)["totals"]["total"], 127);
}

#[test]
fn opencode_rebuilds_an_old_reader_checkpoint_without_a_source_change() {
    let root = tempfile::tempdir().unwrap();
    let db = source(root.path());
    db.execute_batch(
        "CREATE TABLE session_message(id TEXT PRIMARY KEY,session_id TEXT,type TEXT,data TEXT)",
    )
    .unwrap();
    db.execute("INSERT INTO message VALUES('old','s',?1)", [message(10, 1)])
        .unwrap();
    db.execute(
        "INSERT INTO session_message VALUES('new','s','assistant',?1)",
        [message(10, 1)],
    )
    .unwrap();
    let mut backend = core(root.path());
    assert_eq!(refresh(&mut backend)["totals"]["total"], 11);

    // Simulate the previous reader's completed checkpoint and duplicate ledger.
    // The source file itself stays untouched during the upgrade.
    let path = root.path().join("opencode.db");
    let vpath = virtual_path(&path, "opencode:s");
    let (mut physical, _) = backend.load_parser(&path).unwrap();
    let (mut session, _) = backend.load_parser(&vpath).unwrap();
    physical.reader_version = 1;
    physical.source_state =
        json!({"generation":"old-reader","cursor":null,"watermark":{"stage":0,"s0":1,"s1":1}});
    session.source_state["generation"] = json!("old-reader");
    session.count_source(
        "opencode:old".into(),
        "gpt-5#openai",
        1_792_470_000_000,
        Usage {
            input: 10,
            output: 1,
            ..Usage::default()
        },
        false,
    );
    let updated = backend.next_timestamp_ms();
    let ledger = backend.database.as_mut().unwrap();
    let transaction = ledger.transaction().unwrap();
    for log in [&physical, &session] {
        let path = log.path.to_string_lossy();
        checkpoints::upsert_log(
            &transaction,
            &path,
            &serde_json::to_string(log).unwrap(),
            &serde_json::to_string(&LogHead::from_log(log)).unwrap(),
            updated,
        )
        .unwrap();
        metering::write(
            &transaction,
            &path,
            "opencode",
            &log.meter_events.values().cloned().collect::<Vec<_>>(),
        )
        .unwrap();
    }
    transaction.commit().unwrap();
    drop(backend);

    let mut backend = core(root.path());
    assert_eq!(refresh(&mut backend)["totals"]["total"], 11);
    let detail = backend
        .request("session_detail", json!({"id":"opencode:s"}))
        .unwrap();
    assert_eq!(detail["callsTotal"], 1);
    assert_eq!(backend.logs[&path].reader_version, 2);
}

#[test]
fn opencode_generation_paging_resumes_and_unchanged_snapshots_do_no_source_writes() {
    let root = tempfile::tempdir().unwrap();
    let mut db = source(root.path());
    let transaction = db.transaction().unwrap();
    for index in 0..1001 {
        transaction
            .execute(
                "INSERT INTO message VALUES(?1,'s',?2)",
                params![format!("m{index}"), message(1, 1)],
            )
            .unwrap();
    }
    transaction.commit().unwrap();
    let mut backend = core(root.path());
    let first = backend.request("snapshot", json!({})).unwrap();
    assert_eq!(first["totals"]["total"], 2000);
    assert_eq!(backend.reads.pending.len(), 1);
    drop(backend);

    let mut backend = core(root.path());
    assert_eq!(refresh(&mut backend)["totals"]["total"], 2002);
    db.execute("UPDATE message SET data=?1 WHERE id='m0'", [message(3, 1)])
        .unwrap();
    assert_eq!(refresh(&mut backend)["totals"]["total"], 2004);
    let committed = backend.last_synced_at_ms;
    assert_eq!(
        backend.request("snapshot", json!({})).unwrap()["totals"]["total"],
        2004
    );
    assert_eq!(backend.last_synced_at_ms, committed);
}

/// Each call's (output, duration) in the ledger, by output.
fn timed_calls(backend: &AgentHudCore) -> Vec<(i64, Option<i64>)> {
    let db = backend.database.as_ref().unwrap();
    let mut statement = db
        .prepare("SELECT output,duration_ms FROM usage_meter_event ORDER BY output")
        .unwrap();
    let rows = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn opencode_times_a_reply_only_when_it_called_no_tools() {
    let root = tempfile::tempdir().unwrap();
    let db = source(root.path());
    let created = chrono::Utc::now().timestamp_millis() - 60_000;
    let reply = |finish: &str, output: u64| {
        json!({
            "role":"assistant",
            "time":{"created":created,"completed":created + 4_000},
            "finish":finish,
            "modelID":"gpt-5","providerID":"openai",
            "tokens":{"input":10,"output":output}
        })
        .to_string()
    };
    db.execute(
        "INSERT INTO message VALUES('a','s',?1),('b','s',?2)",
        [reply("stop", 100), reply("tool-calls", 50)],
    )
    .unwrap();
    let mut backend = core(root.path());
    refresh(&mut backend);
    assert_eq!(timed_calls(&backend), [(50, None), (100, Some(4_000))]);
}

#[test]
fn grok_inference_records_keep_the_model_calls_own_time() {
    let root = tempfile::tempdir().unwrap();
    let logs = root.path().join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let at = |offset: i64| {
        chrono::DateTime::<chrono::Utc>::from_timestamp_millis(
            chrono::Utc::now().timestamp_millis() - 60_000 + offset,
        )
        .unwrap()
        .to_rfc3339()
    };
    let lines = [
        json!({"msg":"shell.turn.inference_done","sid":"g1","ts":at(0),"event_id":"e1","ctx":{"prompt_tokens":1000,"completion_tokens":200,"model_elapsed_ms":4734,"elapsed_since_turn_start_ms":13684}}),
        json!({"msg":"shell.turn.inference_done","sid":"g1","ts":at(9_000),"event_id":"e2","ctx":{"prompt_tokens":1200,"completion_tokens":300}}),
    ];
    std::fs::write(
        logs.join("unified.jsonl"),
        lines
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>(),
    )
    .unwrap();
    let mut backend = AgentHudCore::new(
        vec![SourceRoot {
            path: logs,
            provider: "grok-cli",
        }],
        root.path().join("hud"),
    );
    refresh(&mut backend);
    assert_eq!(timed_calls(&backend), [(200, Some(4_734)), (300, None)]);
}

#[test]
fn copilot_chat_spans_keep_their_own_time() {
    let root = tempfile::tempdir().unwrap();
    let otel = root.path().join("otel");
    std::fs::create_dir_all(&otel).unwrap();
    let start = chrono::Utc::now().timestamp() - 60;
    let span = |id: &str, end: Option<[i64; 2]>, output: u64| {
        let mut span = json!({
            "type":"span","name":"chat gpt-5","traceId":"t1","spanId":id,
            "startTime":[start,0],
            "attributes":{
                "gen_ai.conversation.id":"c1","gen_ai.operation.name":"chat",
                "gen_ai.response.model":"gpt-5",
                "gen_ai.usage.input_tokens":100,"gen_ai.usage.output_tokens":output
            }
        });
        if let Some(end) = end {
            span["endTime"] = json!(end);
        }
        span
    };
    let lines = [
        span("a", Some([start + 3, 250_000_000]), 200),
        span("b", None, 300),
    ];
    std::fs::write(
        otel.join("spans.jsonl"),
        lines
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>(),
    )
    .unwrap();
    let mut backend = AgentHudCore::new(
        vec![SourceRoot {
            path: otel,
            provider: "copilot",
        }],
        root.path().join("hud"),
    );
    refresh(&mut backend);
    assert_eq!(timed_calls(&backend), [(200, Some(3_250)), (300, None)]);
}

#[test]
fn older_session_headers_are_backfilled_once_even_if_the_database_has_not_changed() {
    for (source, path, old_version) in [("cursor", "state.vscdb", 1), ("zcode", "db.sqlite", 2)] {
        let mut log = crate::Log::new(path.into(), source);
        log.reader_version = old_version;
        log.length = 4096;
        log.offset = log.length;
        let stamp = crate::FileStamp {
            source,
            length: log.length,
            modified: log.modified,
        };
        assert!(crate::needs_read(Some(&LogHead::from_log(&log)), &stamp));
        log.reader_version = reader_version(&log.path, source);
        assert!(!crate::needs_read(Some(&LogHead::from_log(&log)), &stamp));
    }
    let turns = Path::new("clients/cursor/turns-2026-09.jsonl");
    assert_eq!(reader_version(turns, "cursor"), 1);
}

#[test]
fn cursor_sessions_come_from_its_database_and_their_tokens_from_the_turn_log() {
    use agent_hud_agents::hooks::turn_log;
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now().timestamp_millis();
    let state = root.path().join("state.vscdb");
    let db = Connection::open(&state).unwrap();
    db.execute_batch("CREATE TABLE composerHeaders(composerId TEXT PRIMARY KEY, value TEXT)")
        .unwrap();
    let header = |name: &str, at: i64, archived: bool| {
        json!({
            "name": name,
            "createdAt": at - 60_000,
            "lastUpdatedAt": at - 60_000,
            "conversationCheckpointLastUpdatedAt": at,
            "isArchived": archived,
            "workspaceIdentifier": {"uri": {"fsPath": "/repo"}},
        })
        .to_string()
    };
    db.execute(
        "INSERT INTO composerHeaders VALUES('c1', ?1), ('c2', ?2)",
        [
            header("Code quality review", now - 1_000, false),
            header("Old try", now - 5_000, true),
        ],
    )
    .unwrap();
    let folder = root.path().join("clients/cursor");
    fs::create_dir_all(&folder).unwrap();
    let turn = |session: &str, id: &str, input: u64| {
        turn_log::line(&agent_hud_agents::HookEvent {
            source: "cursor".into(),
            session_id: session.into(),
            at_ms: now - 2_000,
            kind: "completion".into(),
            data: json!({"turnId": id, "model": "grok-4.7", "workspace": "/repo",
                         "usage": {"input": input, "output": 10, "read": 600, "write": 0, "reasoning": 0}}),
        })
        .unwrap()
    };
    let log = folder.join(turn_log::file_name(now).unwrap());
    fs::write(
        &log,
        turn("cursor:c1", "g1", 100) + &turn("cursor:c2", "g2", 50),
    )
    .unwrap();
    let mut backend = AgentHudCore::new(
        vec![
            SourceRoot {
                path: state.clone(),
                provider: "cursor",
            },
            SourceRoot {
                path: folder.clone(),
                provider: "cursor",
            },
        ],
        root.path().join("hud"),
    );
    // Both turns count, the archived session's too.
    assert_eq!(refresh(&mut backend)["totals"]["total"], 710 + 660);
    let sessions = backend.request("sessions", json!({"scope":"all"})).unwrap();
    assert_eq!(sessions["total"], 1, "the archived session is not listed");
    let listed = &sessions["items"][0];
    assert_eq!(listed["id"], "cursor:c1");
    assert_eq!(listed["title"], "Code quality review");
    assert_eq!(listed["tokens"], 710);

    // A later turn is read from where the log stopped, onto the same session.
    let mut file = fs::OpenOptions::new().append(true).open(&log).unwrap();
    std::io::Write::write_all(&mut file, turn("cursor:c1", "g3", 200).as_bytes()).unwrap();
    drop(file);
    assert_eq!(refresh(&mut backend)["totals"]["total"], 710 + 660 + 810);
    let detail = backend
        .request("session_detail", json!({"id":"cursor:c1"}))
        .unwrap();
    assert_eq!(detail["usage"]["total"], 710 + 810);
    assert_eq!(detail["calls"].as_array().unwrap().len(), 2);
}

#[test]
fn a_completion_for_an_archived_session_puts_no_placeholder_in_its_place() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now().timestamp_millis();
    let state = root.path().join("state.vscdb");
    let db = Connection::open(&state).unwrap();
    db.execute_batch("CREATE TABLE composerHeaders(composerId TEXT PRIMARY KEY, value TEXT)")
        .unwrap();
    db.execute(
        "INSERT INTO composerHeaders VALUES('kept', ?1)",
        [
            json!({"name": "Code quality review", "createdAt": now - 60_000,
                "conversationCheckpointLastUpdatedAt": now - 2_000, "isArchived": true})
            .to_string(),
        ],
    )
    .unwrap();
    fs::create_dir_all(root.path().join("clients/cursor")).unwrap();
    let mut backend = AgentHudCore::new(
        vec![
            SourceRoot {
                path: state,
                provider: "cursor",
            },
            SourceRoot {
                path: root.path().join("clients/cursor"),
                provider: "cursor",
            },
        ],
        root.path().join("hud"),
    );
    refresh(&mut backend);
    let completion = |session: &str| agent_hud_agents::HookEvent {
        source: "cursor".into(),
        session_id: session.into(),
        at_ms: now - 1_000,
        kind: "completion".into(),
        data: json!({"turnId": format!("{session}-g1"), "model": "grok-4.7", "workspace": "/repo"}),
    };
    backend.ingest_hook_events(vec![
        completion("cursor:kept"),
        completion("cursor:unknown"),
    ]);
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    let placeholders = |sessions: &Value| {
        sessions
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["evidence"] == "completion-hook")
            .map(|s| s["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // The archived session stays hidden; a session no log knows still shows.
    assert_eq!(placeholders(&snapshot["sessions"]), ["cursor:unknown"]);
    let listed = backend.request("sessions", json!({"scope":"all"})).unwrap();
    assert_eq!(placeholders(&listed["items"]), ["cursor:unknown"]);
    // It can be read, and says that it is archived, and where.
    let kept = backend
        .request("session_detail", json!({"id":"cursor:kept"}))
        .unwrap();
    assert_eq!(kept["session"]["archived"], true);
    assert_eq!(kept["session"]["inClient"], "archived");
    assert_eq!(kept["session"]["restores"], false, "Cursor has no way in");
}

struct BotCache {
    root: tempfile::TempDir,
    path: std::path::PathBuf,
}

impl BotCache {
    fn new(last_activity: i64) -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("sand-client-persistence");
        std::fs::create_dir_all(&path).unwrap();
        let cache = Self { root, path };
        cache.write(bot::ACCOUNT_KEY, 1, json!("slot-1"));
        cache.roster(last_activity);
        cache
    }

    fn write(&self, key: &str, schema: u64, value: Value) {
        let record = json!({"schemaVersion": schema, "value": value});
        std::fs::write(
            bot::path(&self.path, key),
            format!("{}\n{record}", serde_json::to_string(key).unwrap()),
        )
        .unwrap();
    }

    fn roster(&self, at: i64) {
        self.write(
            &bot::roster_key("slot-1"),
            4,
            json!({"rows": [{"id": "bot-a", "title": "SEO & AEO Desk", "lastActivityAt": at}]}),
        );
    }

    fn transcript(&self, entries: Value) {
        self.write(
            &bot::transcript_key("slot-1", "bot-a"),
            1,
            json!({"entries": entries}),
        );
    }

    fn backend(&self) -> AgentHudCore {
        AgentHudCore::new(
            vec![SourceRoot {
                path: self.path.clone(),
                provider: "grok-bot",
            }],
            self.root.path().join("hud"),
        )
    }
}

#[test]
fn grok_bots_daily_tokens_land_on_the_rosters_own_bot_session() {
    let now = chrono::Utc::now().timestamp_millis();
    let cache = BotCache::new(now - 1_000);
    let mut backend = cache.backend();
    refresh(&mut backend);
    let id = bot::session_id("slot-1", "bot-a");
    let day = (now / 86_400_000) * 86_400_000;
    let record = |tokens: u64| {
        json!({"source": "grok-bot", "id": id, "title": null, "model": "grok-bot",
               "key": format!("spend-bot-a-{}", day / 1000), "at": day,
               "input": tokens, "output": 0, "read": 0, "write": 0})
    };
    backend.set_account_projection(crate::accounts::AccountProjection {
        session_records: vec![record(4_000)],
        ..Default::default()
    });
    // The day's total grows: the same key replaces it.
    backend.set_account_projection(crate::accounts::AccountProjection {
        session_records: vec![record(9_000)],
        ..Default::default()
    });
    refresh(&mut backend);
    let sessions = backend
        .request("sessions", json!({"scope":"all","sources":["grok-bot"]}))
        .unwrap();
    assert_eq!(sessions["total"], 1, "one session per bot");
    assert_eq!(sessions["items"][0]["id"], id);
    assert_eq!(sessions["items"][0]["title"], "SEO & AEO Desk");
    assert_eq!(sessions["items"][0]["tokens"], 9_000);
}

#[test]
fn grok_bot_session_works_while_a_message_has_no_reply_and_idles_once_answered() {
    let now = chrono::Utc::now().timestamp_millis();
    let user = json!({"kind":"message","role":"user","id":"t1u","requestId":"r1","timestampMs":now - 700_000,"isStreaming":false});
    let reply =
        json!({"kind":"send-message","id":"t1s1","requestId":"r1","timestampMs":now - 600_000});
    let cache = BotCache::new(now - 5_000);
    cache.transcript(json!([user.clone()]));
    let mut backend = cache.backend();
    let state = |backend: &mut AgentHudCore| {
        refresh(backend);
        let sessions = backend
            .request("sessions", json!({"scope":"all","sources":["grok-bot"]}))
            .unwrap();
        sessions["items"][0]["state"].as_str().unwrap().to_owned()
    };
    assert_eq!(state(&mut backend), "running");
    // While it works the roster is looked at again, every 10 seconds.
    assert!(backend.reads.bot_poll.is_some());
    assert!(!backend.look());
    backend.reads.bot_poll.as_mut().unwrap().0 = 0;
    assert!(backend.look());
    assert!(backend.reads.bot_poll.is_none());
    // A pass the poll made due takes it too and reads the roster again, so
    // the next pass is due 10 seconds on, not at once for as long as the
    // turn works.
    assert_eq!(state(&mut backend), "running");
    backend.reads.bot_poll.as_mut().unwrap().0 = 0;
    assert!(backend.next_pass_due().unwrap() <= std::time::Instant::now());
    backend.file_changes(Some(Default::default()));
    backend.collect();
    assert!(backend.reads.bot_poll.as_ref().unwrap().0 > 0);
    assert!(backend.next_pass_due().unwrap() > std::time::Instant::now());
    cache.transcript(json!([user, reply]));
    cache.roster(now - 600_000);
    assert_eq!(state(&mut backend), "idle");
    assert!(backend.reads.bot_poll.is_none());
}

/// A Copilot session reported three ways: its `session.shutdown` totals, two
/// OTel chat spans and its session store's rows. Each call counts once, from
/// the store, whichever source is read first.
#[test]
fn copilots_session_store_counts_a_session_once_over_otel_and_shutdown_totals() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("session-state");
    let session = state.join("c1");
    std::fs::create_dir_all(&session).unwrap();
    let at = chrono::Utc::now() - chrono::Duration::minutes(5);
    let stamp = |seconds: i64| (at + chrono::Duration::seconds(seconds)).to_rfc3339();
    let shutdown = json!({"type":"session.shutdown","id":"e2","timestamp":stamp(30),"data":{
        "modelMetrics":{"gpt-5":{"usage":{"inputTokens":9_000,"outputTokens":900,"cacheReadTokens":0}}}}});
    std::fs::write(
        session.join("events.jsonl"),
        format!(
            "{}\n{}\n{}\n",
            json!({"type":"session.start","id":"e1","timestamp":stamp(0),"data":{"context":{"cwd":"/w/repo"}}}),
            shutdown,
            shutdown,
        ),
    )
    .unwrap();
    let otel = root.path().join("otel");
    std::fs::create_dir_all(&otel).unwrap();
    let span = |id: &str| {
        json!({"type":"span","name":"chat gpt-5","traceId":"t1","spanId":id,
            "startTime":[at.timestamp() + 1,0],"endTime":[at.timestamp() + 2,0],
            "attributes":{"gen_ai.conversation.id":"c1","gen_ai.operation.name":"chat",
                "gen_ai.response.model":"gpt-5",
                "gen_ai.usage.input_tokens":4_000,"gen_ai.usage.output_tokens":400}})
    };
    std::fs::write(
        otel.join("spans.jsonl"),
        format!("{}\n{}\n", span("a"), span("b")),
    )
    .unwrap();
    let store = root.path().join("session-store.db");
    let db = Connection::open(&store).unwrap();
    db.execute_batch(
        "CREATE TABLE sessions(id TEXT PRIMARY KEY,cwd TEXT,created_at TEXT);
         CREATE TABLE assistant_usage_events(id INTEGER PRIMARY KEY AUTOINCREMENT,
           session_id TEXT,turn_index INTEGER,model TEXT,copilot_usage_model TEXT,
           input_tokens INTEGER,output_tokens INTEGER,cache_read_tokens INTEGER,
           cache_write_tokens INTEGER,reasoning_tokens INTEGER,total_nano_aiu INTEGER,
           duration_ms INTEGER,created_at TEXT);",
    )
    .unwrap();
    let row = |seconds: i64, input: i64, read: i64| {
        db.execute(
            "INSERT INTO assistant_usage_events(session_id,turn_index,model,input_tokens,
               output_tokens,cache_read_tokens,cache_write_tokens,reasoning_tokens,duration_ms,
               created_at) VALUES('c1',0,'gpt-5',?1,100,?2,0,0,1500,?3)",
            params![input, read, stamp(seconds)],
        )
        .unwrap();
    };
    row(1, 1_000, 800);
    row(2, 2_000, 0);
    let roots = |order: &[&Path]| {
        order
            .iter()
            .map(|path| SourceRoot {
                path: path.to_path_buf(),
                provider: "copilot",
            })
            .collect::<Vec<_>>()
    };
    // Without the store the spans count, and without them the shutdown
    // totals, the repeated one once.
    for (order, total) in [
        (vec![state.as_path(), otel.as_path()], 8_800),
        (vec![state.as_path()], 9_900),
    ] {
        let hud = tempfile::tempdir().unwrap();
        let mut backend = AgentHudCore::new(roots(&order), hud.path().join("hud"));
        assert_eq!(refresh(&mut backend)["totals"]["total"], total, "{order:?}");
    }
    for order in [
        [state.as_path(), otel.as_path(), store.as_path()],
        [store.as_path(), otel.as_path(), state.as_path()],
    ] {
        let hud = tempfile::tempdir().unwrap();
        let mut backend = AgentHudCore::new(roots(&order), hud.path().join("hud"));
        let snapshot = refresh(&mut backend);
        // Two calls: 1,000 + 100 and 2,000 + 100, the cache read inside the first.
        assert_eq!(snapshot["totals"]["total"], 3_200, "{order:?}");
        assert_eq!(
            timed_calls(&backend),
            [(100, Some(1_500)), (100, Some(1_500))]
        );
        let sessions = backend.request("sessions", json!({"scope":"all"})).unwrap();
        assert_eq!(sessions["total"], 1, "{order:?}: one session");
        assert_eq!(sessions["items"][0]["id"], "copilot:c1");
    }
}

/// Qoder and Qoder CN, each a client of its own: Claude Code's lines with
/// Qoder's input, a sub-agent under its session, and Qoder CN's older store.
#[test]
fn qoder_sessions_are_read_as_claude_lines_under_their_own_clients() {
    let root = tempfile::tempdir().unwrap();
    let session = "11111111-1111-4111-8111-111111111111";
    let at = chrono::Utc::now() - chrono::Duration::minutes(5);
    let stamp = |seconds: i64| (at + chrono::Duration::seconds(seconds)).to_rfc3339();
    let write = |path: PathBuf, lines: &[Value]| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = lines.iter().map(|l| format!("{l}\n")).collect::<String>();
        std::fs::write(path, text).unwrap();
    };
    let qoder = root.path().join(".qoder/projects");
    let project = qoder.join("-w-app");
    write(
        project.join(format!("{session}.jsonl")),
        &[
            json!({"type":"user","uuid":"u1","timestamp":stamp(0),"sessionId":session,"cwd":"/w/app","message":{"role":"user","content":"help me"}}),
            json!({"type":"assistant","uuid":"a1","timestamp":stamp(4),"sessionId":session,"message":{"id":"m1","role":"assistant","model":"auto","usage":{"input_tokens":1_000,"cache_read_input_tokens":800,"output_tokens":30},"content":[{"type":"text","text":"done"}]}}),
        ],
    );
    write(
        project.join(session).join("subagents/agent-7.jsonl"),
        &[
            json!({"type":"user","uuid":"s1","timestamp":stamp(1),"sessionId":"agent-7","message":{"role":"user","content":"look"}}),
            json!({"type":"assistant","uuid":"s2","timestamp":stamp(2),"sessionId":"agent-7","message":{"id":"m2","usage":{"input_tokens":50,"output_tokens":5}}}),
        ],
    );
    let cn = root.path().join(".qoder-cn/projects");
    write(
        cn.join("-w-cn")
            .join("22222222-2222-4222-8222-222222222222.jsonl"),
        &[
            json!({"type":"assistant","uuid":"a1","timestamp":stamp(3),"sessionId":"22222222-2222-4222-8222-222222222222","message":{"id":"m3","usage":{"input_tokens":10,"output_tokens":1}}}),
        ],
    );
    let legacy = root
        .path()
        .join("QoderCN/SharedClientCache/cache/db/local.db");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    let db = Connection::open(&legacy).unwrap();
    db.execute_batch(
        "CREATE TABLE chat_session(session_id TEXT,project_name TEXT);
         CREATE TABLE chat_message(id TEXT,session_id TEXT,request_id TEXT,role TEXT,
           token_info TEXT,model_info TEXT,gmt_create INTEGER);",
    )
    .unwrap();
    db.execute(
        "INSERT INTO chat_message VALUES('old','legacy-1','r','assistant',
           '{\"prompt_tokens\":300,\"cached_tokens\":200,\"completion_tokens\":20}',
           '{\"model_key\":\"dmodel\"}',?1)",
        [at.timestamp_millis()],
    )
    .unwrap();
    let mut backend = AgentHudCore::new(
        vec![
            SourceRoot {
                path: qoder,
                provider: "qoder",
            },
            SourceRoot {
                path: cn,
                provider: "qoder-cn",
            },
            SourceRoot {
                path: legacy,
                provider: "qoder-cn",
            },
        ],
        root.path().join("hud"),
    );
    let snapshot = refresh(&mut backend);
    // 1,030 and the sub-agent's 55 for Qoder, 11 and 320 for Qoder CN.
    assert_eq!(snapshot["totals"]["total"], 1_416);
    let sessions = backend
        .request("sessions", json!({"scope":"all","rootsOnly":false}))
        .unwrap();
    let mut rows = sessions["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["source"].as_str().unwrap().to_owned(),
                s["id"].as_str().unwrap().to_owned(),
                s["parentId"].as_str().map(str::to_owned),
                s["tokens"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    rows.sort();
    let row = |source: &str, id: &str, parent: Option<&str>, tokens| {
        (
            source.to_owned(),
            id.to_owned(),
            parent.map(str::to_owned),
            tokens,
        )
    };
    assert_eq!(
        rows,
        [
            // A session's row holds its sub-agents' tokens too.
            row("qoder", session, None, 1_085),
            row("qoder", "agent-7", Some(session), 55),
            row("qoder-cn", "22222222-2222-4222-8222-222222222222", None, 11),
            row("qoder-cn", "legacy-1", None, 320),
        ]
    );
    let detail = backend
        .request("session_detail", json!({"id":session}))
        .unwrap();
    assert_eq!(detail["usage"]["cacheRead"], 800);
}

/// A classic Cline task's messages: its words, then one request per count.
fn cline_task(start: i64, requests: &[(i64, u64)]) -> String {
    let mut messages = vec![json!({"ts":start,"type":"say","say":"task","text":"Fix the build"})];
    for (at, input) in requests {
        let counts = json!({"tokensIn":input,"tokensOut":10,"cacheReads":0,"cacheWrites":0});
        messages.push(
            json!({"ts":at,"type":"say","say":"api_req_started","text":counts.to_string(),
            "modelInfo":{"modelId":"claude-sonnet-4-5","providerId":"anthropic"}}),
        );
    }
    Value::Array(messages).to_string()
}

#[test]
fn a_cline_task_in_two_editors_counts_once_and_a_session_keeps_its_sub_agent() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now().timestamp_millis();
    let editor = |name: &str| {
        root.path()
            .join(name)
            .join("User/globalStorage/saoudrizwan.claude-dev/tasks")
    };
    let (code, cursor) = (editor("Code"), editor("Cursor"));
    let task = cline_task(now - 60_000, &[(now - 50_000, 100), (now - 40_000, 200)]);
    for tasks in [&code, &cursor] {
        fs::create_dir_all(tasks.join("1761700000000")).unwrap();
        fs::write(tasks.join("1761700000000/ui_messages.json"), &task).unwrap();
    }
    let sessions = root.path().join(".cline/data/sessions");
    let folder = sessions.join("s1");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("s1.json"),
        json!({"version":1,"session_id":"s1","model":"claude-sonnet-4-5","provider":"anthropic",
               "cwd":"/repo","metadata":{"title":"Ship it"}})
        .to_string(),
    )
    .unwrap();
    let call = |id: &str, at: i64, input: u64| json!({"id":id,"role":"assistant","ts":at,"metrics":{"inputTokens":input,"outputTokens":5,"cacheReadTokens":40,"cacheWriteTokens":0}});
    fs::write(
        folder.join("s1.messages.json"),
        json!({"sessionId":"s1","messages":[call("m1", now - 30_000, 100)]}).to_string(),
    )
    .unwrap();
    fs::write(
        folder.join("helper.messages.json"),
        json!({"sessionId":"s1__helper","messages":[call("m2", now - 20_000, 50)]}).to_string(),
    )
    .unwrap();
    let mut backend = AgentHudCore::new(
        [&code, &cursor, &sessions]
            .into_iter()
            .map(|path| SourceRoot {
                path: path.clone(),
                provider: "cline",
            })
            .collect(),
        root.path().join("hud"),
    );
    // The task's two requests once (110 + 210), the session's call (60
    // fresh + 40 read + 5) and its sub-agent's (10 + 40 + 5).
    assert_eq!(refresh(&mut backend)["totals"]["total"], 320 + 105 + 55);
    let listed = backend
        .request("sessions", json!({"scope":"all","sources":["cline"]}))
        .unwrap();
    assert_eq!(listed["total"], 2, "the sub-agent nests under its session");
    let titles = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert!(titles.contains(&"Fix the build".to_owned()), "{titles:?}");
    assert!(titles.contains(&"Ship it".to_owned()), "{titles:?}");
    let detail = backend
        .request("session_detail", json!({"id":"cline:s1"}))
        .unwrap();
    assert_eq!(detail["children"][0]["id"], "cline:s1__helper");

    // The task is written again whole with one more request: only it is new.
    let task = cline_task(
        now - 60_000,
        &[
            (now - 50_000, 100),
            (now - 40_000, 200),
            (now - 10_000, 400),
        ],
    );
    fs::write(code.join("1761700000000/ui_messages.json"), task).unwrap();
    assert_eq!(
        refresh(&mut backend)["totals"]["total"],
        320 + 410 + 105 + 55
    );
}

#[test]
fn minimax_code_uses_the_local_ledger_and_resumes_without_double_counting() {
    let root = tempfile::tempdir().unwrap();
    let store = root.path().join("runtime-state.sqlite");
    let now = chrono::Utc::now().timestamp_millis();
    let db = Connection::open(&store).unwrap();
    db.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE local_runtime_sessions (
            session_id TEXT PRIMARY KEY, title TEXT, workspace_dir TEXT, updated_at_ms INTEGER,
            created_at_ms INTEGER
         );
         CREATE TABLE local_runtime_token_usage (
            id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, model TEXT,
            ts INTEGER NOT NULL, input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL,
            reasoning_tokens INTEGER NOT NULL, cache_read_tokens INTEGER NOT NULL,
            cache_write_tokens INTEGER NOT NULL
         );",
    )
    .unwrap();
    db.execute(
        "INSERT INTO local_runtime_sessions VALUES ('s1','A MiniMax session','/repo',?1,?1)",
        [now - 80_000],
    )
    .unwrap();
    let insert = |at| {
        db.execute(
            "INSERT INTO local_runtime_token_usage
              (session_id,model,ts,input_tokens,output_tokens,reasoning_tokens,
               cache_read_tokens,cache_write_tokens)
              VALUES ('s1','minimax/MiniMax-M3.1-Flash',?1,15,4,1,30,2)",
            [at],
        )
        .unwrap();
    };
    let hud = root.path().join("hud");
    let source = || SourceRoot {
        path: store.clone(),
        provider: "minimax-code",
    };
    insert(now - 60_000);
    let mut backend = AgentHudCore::new(vec![source()], hud.clone());
    assert_eq!(refresh(&mut backend)["totals"]["total"], 52);
    assert_eq!(refresh(&mut backend)["totals"]["total"], 52);
    let list = |backend: &mut AgentHudCore| {
        backend
            .request(
                "sessions",
                json!({"scope":"all","sources":["minimax-code"]}),
            )
            .unwrap()
    };
    let listed = list(&mut backend);
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["items"][0]["id"], "minimax-code:s1");
    assert_eq!(listed["items"][0]["title"], "A MiniMax session");

    // Neither change writes a token row; a title can change without a new
    // timestamp as well.
    db.execute(
        "UPDATE local_runtime_sessions SET title='Renamed' WHERE session_id='s1'",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO local_runtime_sessions VALUES ('s2','No calls yet','/other',NULL,?1)",
        [now - 50_000],
    )
    .unwrap();
    assert_eq!(refresh(&mut backend)["totals"]["total"], 52);
    let check_sessions = |backend: &mut AgentHudCore| {
        let listed = list(backend);
        assert_eq!(listed["total"], 2);
        let items = listed["items"].as_array().unwrap();
        assert!(items
            .iter()
            .any(|s| s["id"] == "minimax-code:s1" && s["title"] == "Renamed"));
        assert!(items
            .iter()
            .any(|s| s["id"] == "minimax-code:s2" && s["title"] == "No calls yet"));
    };
    check_sessions(&mut backend);
    assert_eq!(refresh(&mut backend)["totals"]["total"], 52);
    insert(now - 30_000);
    assert_eq!(refresh(&mut backend)["totals"]["total"], 104);
    let iso = |at| {
        chrono::DateTime::from_timestamp_millis(at)
            .unwrap()
            .to_rfc3339()
    };
    let stats = backend
        .request(
            "statistics",
            json!({"from":iso(now-86_400_000),"to":iso(now+60_000),"bucketMinutes":1440,
                   "providers":["minimax-code"],"tokenKinds":["input","output","cacheWrite","reasoning"],
                   "timeZone":"Asia/Shanghai"}),
        )
        .unwrap();
    assert_eq!(stats["totals"]["selectedTokens"], 44);
    assert_eq!(stats["providers"][0]["id"], "minimax-code");
    // Restore the v1 reader's completed checkpoint, keeping its last call.
    // No changes are made to the source between this and the v2 refresh.
    let path = crate::log_files::native_path(&store);
    let (mut checkpoint, _) = backend.load_parser(&path).unwrap();
    checkpoint.reader_version = 1;
    let generation = checkpoint.source_state["generation"].clone();
    assert_eq!(checkpoint.source_state["watermark"]["after"], 2);
    let updated = backend.next_timestamp_ms();
    checkpoints::upsert_log(
        backend.database.as_ref().unwrap(),
        &path.to_string_lossy(),
        &serde_json::to_string(&checkpoint).unwrap(),
        &serde_json::to_string(&LogHead::from_log(&checkpoint)).unwrap(),
        updated,
    )
    .unwrap();
    drop(backend);
    let mut backend = AgentHudCore::new(vec![source()], hud);
    assert_eq!(refresh(&mut backend)["totals"]["total"], 104);
    check_sessions(&mut backend);
    let (checkpoint, _) = backend.load_parser(&path).unwrap();
    assert_eq!(checkpoint.reader_version, 2);
    assert_eq!(checkpoint.source_state["watermark"]["after"], 2);
    assert_eq!(checkpoint.source_state["generation"], generation);
}

#[test]
fn goose_calls_come_from_its_ledger_and_its_names_from_its_sessions() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("goose/sessions");
    std::fs::create_dir_all(&folder).unwrap();
    let now = chrono::Utc::now().timestamp();
    let db = Connection::open(folder.join("sessions.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE sessions (id TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', description TEXT NOT NULL DEFAULT '', working_dir TEXT NOT NULL, updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, provider_name TEXT, model_config_json TEXT, archived_at TIMESTAMP, parent_session_id TEXT);
         CREATE TABLE usage_ledger (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, created_timestamp INTEGER NOT NULL, model TEXT, input_tokens INTEGER, output_tokens INTEGER, total_tokens INTEGER, cache_read_tokens INTEGER, cache_write_tokens INTEGER, cost REAL, cost_source TEXT, is_compaction INTEGER DEFAULT 0);
         INSERT INTO sessions (id, working_dir, provider_name, model_config_json) VALUES ('20261104_1', '/repo', 'anthropic', '{\"model_name\":\"claude-sonnet-4-5\"}');",
    )
    .unwrap();
    db.execute(
        "INSERT INTO usage_ledger (session_id, created_timestamp, model, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens) VALUES ('20261104_1', ?1, 'claude-sonnet-4-5', 1000, 50, 800, 0)",
        [now - 30],
    )
    .unwrap();
    let mut backend = AgentHudCore::new(
        vec![SourceRoot {
            path: folder.clone(),
            provider: "goose",
        }],
        root.path().join("hud"),
    );
    assert_eq!(refresh(&mut backend)["totals"]["total"], 1050);
    // Goose names the session after its first call.
    db.execute(
        "UPDATE sessions SET name='Tidy the repo', updated_at=datetime('now','+1 second') WHERE id='20261104_1'",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO usage_ledger (session_id, created_timestamp, input_tokens, output_tokens) VALUES ('20261104_1', ?1, 300, 20)",
        [now - 10],
    )
    .unwrap();
    assert_eq!(refresh(&mut backend)["totals"]["total"], 1050 + 320);
    let listed = backend
        .request("sessions", json!({"scope":"all","sources":["goose"]}))
        .unwrap();
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["items"][0]["id"], "goose:20261104_1");
    assert_eq!(listed["items"][0]["title"], "Tidy the repo");
    assert_eq!(listed["items"][0]["model"], "claude-sonnet-4-5");
}

#[test]
fn devin_sessions_take_their_client_from_the_hooks_and_count_once() {
    // Devin Desktop's Devin Local is the Devin CLI over ACP: both write this
    // one store, and only a session's hook origin says which drove it.
    let root = tempfile::tempdir().unwrap();
    let now = chrono::Utc::now();
    let store = root.path().join("sessions.db");
    let db = Connection::open(&store).unwrap();
    db.execute_batch(
        "CREATE TABLE sessions(id TEXT PRIMARY KEY,working_directory TEXT NOT NULL,backend_type TEXT NOT NULL,model TEXT NOT NULL,agent_mode TEXT NOT NULL,created_at INTEGER NOT NULL,last_activity_at INTEGER NOT NULL,title TEXT,hidden INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE message_nodes(row_id INTEGER PRIMARY KEY AUTOINCREMENT,session_id TEXT NOT NULL,node_id INTEGER NOT NULL,parent_node_id INTEGER,chat_message TEXT NOT NULL,created_at INTEGER NOT NULL);",
    )
    .unwrap();
    let at = now.timestamp();
    for (id, title) in [
        ("d1", "Desktop task"),
        ("c1", "Terminal task"),
        ("q1", "No hooks"),
    ] {
        db.execute(
            "INSERT INTO sessions VALUES(?1,'/repo','windsurf','swe-1.6','normal',?2,?2,?3,0)",
            params![id, at, title],
        )
        .unwrap();
        db.execute(
            "INSERT INTO message_nodes(session_id,node_id,chat_message,created_at) VALUES(?1,1,?2,?3)",
            params![
                id,
                json!({"role":"assistant","message_id":format!("m-{id}"),"metadata":{"request_id":format!("r-{id}"),"generation_model":"swe-1.6","created_at":now.to_rfc3339(),"metrics":{"input_tokens":100,"output_tokens":20}}}).to_string(),
                at
            ],
        )
        .unwrap();
    }
    drop(db);
    let mut backend = AgentHudCore::new(
        vec![SourceRoot {
            path: store,
            provider: "devin",
        }],
        root.path().join("hud"),
    );
    let origin = |id: &str, host: &str, surface: &str| agent_hud_agents::HookEvent {
        source: "devin".into(),
        session_id: format!("devin:{id}"),
        at_ms: now.timestamp_millis() - 5_000,
        kind: "origin".into(),
        data: json!({"hostVerified":true,"host":host,"navigationTarget":null,"surface":surface}),
    };
    backend.ingest_hook_events(vec![
        origin("d1", "desktop", "desktop:devin"),
        origin("c1", "cli", "cli:iterm"),
    ]);
    // Each call once, whichever client drove it.
    assert_eq!(refresh(&mut backend)["totals"]["total"], 3 * 120);
    let sessions = backend.request("sessions", json!({"scope":"all"})).unwrap();
    let listed = |id: &str| {
        sessions["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == format!("devin:{id}"))
            .cloned()
            .unwrap()
    };
    let desktop = listed("d1");
    assert_eq!(desktop["client"], "Devin Desktop");
    assert_eq!(
        desktop["origins"],
        json!({"init":"desktop:devin","latest":"desktop:devin"})
    );
    assert_eq!(desktop["surface"], "desktop:devin");
    assert_eq!(desktop["tokens"], 120);
    let cli = listed("c1");
    assert_eq!(cli["client"], "Devin CLI");
    assert_eq!(cli["origins"]["latest"], "cli:iterm");
    assert_eq!(cli["surface"], "cli:iterm");
    // With hooks off nothing tells the two apart: the agent's own name.
    let unknown = listed("q1");
    assert!(unknown["client"].is_null(), "{unknown}");
    assert_eq!(unknown["origins"]["latest"], "others:devin");
    assert_eq!(unknown["surface"], "others:devin");
}

/// A client that touches its database without adding to it leaves its
/// sessions' rows and the meter view as they are, and a new call has the view
/// read that session again alone: neither rebuilds it from the whole ledger
/// (Antigravity rewrote the write-ahead logs of 67 conversations every few
/// seconds, and each pass read a month of every log's usage again).
#[test]
fn a_database_read_again_with_nothing_new_keeps_its_sessions_and_the_meter_view() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("session-state");
    let session = state.join("c1");
    std::fs::create_dir_all(&session).unwrap();
    let at = chrono::Utc::now() - chrono::Duration::minutes(5);
    let stamp = |seconds: i64| (at + chrono::Duration::seconds(seconds)).to_rfc3339();
    let log = session.join("events.jsonl");
    std::fs::write(
        &log,
        format!(
            "{}\n",
            json!({"type":"session.start","id":"e1","timestamp":stamp(0),"data":{"context":{"cwd":"/w/repo"}}}),
        ),
    )
    .unwrap();
    let store = root.path().join("session-store.db");
    let db = Connection::open(&store).unwrap();
    db.execute_batch(
        "CREATE TABLE sessions(id TEXT PRIMARY KEY,cwd TEXT,created_at TEXT);
         CREATE TABLE assistant_usage_events(id INTEGER PRIMARY KEY AUTOINCREMENT,
           session_id TEXT,turn_index INTEGER,model TEXT,copilot_usage_model TEXT,
           input_tokens INTEGER,output_tokens INTEGER,cache_read_tokens INTEGER,
           cache_write_tokens INTEGER,reasoning_tokens INTEGER,total_nano_aiu INTEGER,
           duration_ms INTEGER,created_at TEXT);",
    )
    .unwrap();
    let row = |seconds: i64, input: i64| {
        db.execute(
            "INSERT INTO assistant_usage_events(session_id,turn_index,model,input_tokens,
               output_tokens,cache_read_tokens,cache_write_tokens,reasoning_tokens,duration_ms,
               created_at) VALUES('c1',0,'gpt-5',?1,100,0,0,0,1500,?2)",
            params![input, stamp(seconds)],
        )
        .unwrap();
    };
    row(1, 1_000);
    let roots = || {
        [state.as_path(), store.as_path()]
            .map(|path| SourceRoot {
                path: path.to_path_buf(),
                provider: "copilot",
            })
            .into_iter()
            .collect::<Vec<_>>()
    };
    let hud = root.path().join("hud");
    let mut backend = AgentHudCore::new(roots(), hud.clone());
    assert_eq!(refresh(&mut backend)["totals"]["total"], 1_100);
    let written = |backend: &AgentHudCore| -> i64 {
        backend
            .database
            .as_ref()
            .unwrap()
            .query_row(
                "SELECT updated_at_ms FROM ingestion_logs WHERE path=?1",
                [log.to_string_lossy()],
                |row| row.get(0),
            )
            .unwrap()
    };
    let synced = |backend: &AgentHudCore| backend.last_synced_at_ms;
    let (first, cursor) = (written(&backend), synced(&backend));
    assert!(backend.meters.view.is_some() && backend.usage_projection.is_some());

    // The file changes and its sessions do not.
    db.execute_batch("PRAGMA user_version=7").unwrap();
    backend.file_changes(None);
    backend.collect();
    assert!(synced(&backend) > cursor, "the database was read again");
    assert_eq!(written(&backend), first, "the session's row stays");
    assert!(backend.meters.view.is_some() && backend.meters.changes.is_empty());
    assert!(backend.usage_projection.is_some());

    // A new call: the view stays and reads this session again.
    row(2, 2_000);
    backend.file_changes(None);
    backend.collect();
    assert!(written(&backend) > first);
    assert!(backend.meters.view.is_some());
    assert_eq!(
        backend.meters.changes.iter().collect::<Vec<_>>(),
        [&log.to_string_lossy().into_owned()]
    );
    let total = refresh(&mut backend)["totals"]["total"].clone();
    assert_eq!(total, 3_200);
    let calls = timed_calls(&backend);
    // The same as a start that reads the whole ledger.
    drop(backend);
    let mut fresh = AgentHudCore::new(roots(), hud);
    assert_eq!(refresh(&mut fresh)["totals"]["total"], total);
    assert_eq!(timed_calls(&fresh), calls);
}

#[test]
fn gemini_refreshes_cached_sessions_without_counting_prefetch_as_usage() {
    let root = tempfile::tempdir().unwrap();
    let cache = root
        .path()
        .join("Library/Caches/com.google.GeminiMacOS/Gemini");
    let profile = cache.join("user1");
    std::fs::create_dir_all(&profile).unwrap();
    let db = Connection::open(profile.join("ChatInfo2.store")).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL;
        CREATE TABLE ZCHATINFOSTOREDMODEL(ZCHATUUID TEXT,ZROBINCONVERSATIONID TEXT,ZLASTUPDATEDTIME REAL);
        INSERT INTO ZCHATINFOSTOREDMODEL VALUES
        ('c_1234567890abcdef','c_ffffffffffffffff',unixepoch()-978307210),
        ('c_0000000000000000','',unixepoch()-978307200),
        ('c_bad?redirect','x',unixepoch()-978307200);").unwrap();
    let mut backend = AgentHudCore::new(
        vec![SourceRoot {
            path: cache,
            provider: "gemini",
        }],
        root.path().join("hud"),
    );
    let sessions = |core: &mut AgentHudCore| {
        refresh(core);
        let page = core.request("sessions", json!({"scope":"all"})).unwrap();
        assert_eq!(page["total"], 1);
        page["items"][0].clone()
    };
    let chat = sessions(&mut backend);
    assert_eq!(chat["id"], "gemini:c_1234567890abcdef");
    assert_eq!(chat["tokens"], 0);
    assert_eq!(chat["title"], "Gemini Chat · 90abcdef");
    assert_eq!(chat["navigationTarget"]["id"], "c_1234567890abcdef");
    std::fs::create_dir_all(
        root.path()
            .join(".gemini/tasks/users/user1/c_1234567890abcdef"),
    )
    .unwrap();
    db.execute_batch("UPDATE ZCHATINFOSTOREDMODEL SET ZLASTUPDATEDTIME=ZLASTUPDATEDTIME+5")
        .unwrap();
    // No filesystem event while the client holds its WAL open.
    backend.file_changes(Some(Default::default()));
    assert!(backend.look());
    let task = sessions(&mut backend);
    assert_eq!(task["title"], "Gemini Task · 90abcdef");
    assert_ne!(task["updatedAt"], chat["updatedAt"]);
    assert_eq!(sessions(&mut backend)["id"], chat["id"]);
}
