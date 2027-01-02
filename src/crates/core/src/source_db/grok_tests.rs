use super::*;
use crate::SourceRoot;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fs;

const ID: &str = "8ebb5a2f-355f-4bde-bbd5-b19724c71d6e";

#[test]
fn grok_build_replays_the_host_turn_even_when_the_export_has_no_ids() {
    // The host stores protobuf references in the current root, even when
    // the JSONL export and the model's prompt history have no turn metadata.
    fn bytes(field: u8, value: &[u8]) -> Vec<u8> {
        let mut out = ms(field, value.len() as i64);
        out[0] |= 2;
        out.extend(value);
        out
    }
    fn ms(field: u8, mut v: i64) -> Vec<u8> {
        let mut out = if field < 16 {
            vec![field << 3]
        } else {
            vec![(field << 3) | 128, field >> 4]
        };
        while v > 127 {
            out.push((v as u8) | 128);
            v >>= 7;
        }
        out.push(v as u8);
        out
    }
    let root = tempfile::tempdir().unwrap();
    let host = root.path().join("agent-host-daemon");
    let sessions = host.join("sessions");
    let folder = sessions.join(ID);
    let export = host.join("projects/repo/agent-transcripts").join(ID);
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(&export).unwrap();
    let now = chrono::Utc::now().timestamp_millis();
    let meta = json!({"schemaVersion":1,"sessionId":ID,"origin":"host-native","workspacePaths":["/repo"],"title":"hihi","updatedAtMs":now});
    fs::write(folder.join("meta.json"), meta.to_string()).unwrap();
    fs::write(export.join(format!("{ID}.jsonl")),
        format!("{}\n",json!({"role":"user","message":{"content":[{"type":"text","text":"<user_query>hihi</user_query>"}]}}))).unwrap();
    let db = Connection::open(folder.join("session.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE ItemTable (key TEXT PRIMARY KEY, value TEXT);
        CREATE TABLE cursorDiskKV (key TEXT PRIMARY KEY, value BLOB);",
    )
    .unwrap();
    let put = |key: &str, data: Vec<u8>| {
        db.execute(
            "INSERT INTO cursorDiskKV VALUES (?1, ?2)",
            rusqlite::params![key, data],
        )
        .unwrap();
    };
    let blob = |n: u8, data: Vec<u8>| {
        put(
            &format!("agentKv:blob:{}", format!("{n:02x}").repeat(32)),
            data,
        );
        [n; 32]
    };
    let user = blob(
        1,
        [bytes(1, b"hihi"), bytes(2, b"sent-id"), ms(25, now - 500)].concat(),
    );
    let thought = blob(2, bytes(3, &bytes(1, b"private")));
    let reply = blob(
        3,
        bytes(
            1,
            &[
                bytes(1, b"Hello"),
                ms(2, now - 100),
                ms(3, now - 20),
                bytes(4, b"reply-id"),
            ]
            .concat(),
        ),
    );
    let run = [bytes(1, b"turn-id"), ms(2, 2), ms(4, now - 10)].concat();
    let turn = [
        bytes(1, &user),
        bytes(2, &thought),
        bytes(2, &reply),
        bytes(3, b"turn-id"),
        bytes(17, &run),
    ]
    .concat();
    blob(4, bytes(1, &turn));
    let root_at = |n: u8, turns: [u64; 2], last: u8| {
        let index = json!({"version":1,"turns":turns,"lastTurn":format!("{last:02x}").repeat(32)})
            .to_string();
        blob(
            n,
            [
                (index.len() as u32).to_le_bytes().as_slice(),
                index.as_bytes(),
            ]
            .concat(),
        );
        let manifest = json!({"sessionId":ID,"manifestVersion":2,
            "listHeads":{"turns":turns[1],"prompt":0},"latestRootBlobIdHex":format!("{n:02x}").repeat(32)});
        db.execute(
            "INSERT OR REPLACE INTO ItemTable VALUES ('agentHost:sessionManifest', ?1)",
            [manifest.to_string()],
        )
        .unwrap();
    };
    root_at(5, [0, 0], 4);
    let mut core = AgentHudCore::new(
        vec![SourceRoot {
            provider: "cursor",
            path: sessions,
        }],
        root.path().join("hud"),
    );
    assert_eq!(list(&mut core)[0]["clientId"], "grok-build");
    let id = format!("cursor:{ID}");
    let detail = core
        .request("session_detail", json!({"id":id,"messageTail":true}))
        .unwrap();
    let rows = &detail["messages"];
    assert_eq!(rows[0]["turnId"], "turn-id", "{rows}");
    assert_eq!(rows[0]["id"], "sent-id");
    assert_eq!(rows[0]["text"], "hihi");
    assert_eq!(rows[1]["turnId"], "turn-id");
    assert_eq!(rows[1]["id"], "reply-id");
    assert_eq!(rows[1]["text"], "Hello");
    assert_eq!(rows.as_array().unwrap().len(), 2);
    let transcript = core
        .request("session_transcript", json!({"source":"cursor","id":id}))
        .unwrap();
    let facts = &transcript["facts"];
    assert_eq!(facts[0]["TurnStarted"]["at_ms"], now - 500, "{facts}");
    assert_eq!(facts[1]["Item"]["turn"], "turn-id");
    assert_eq!(facts[1]["Item"]["at_ms"], now - 100);
    assert_eq!(facts[2]["TurnEnded"]["at_ms"], now - 10);
    assert_eq!(facts[2]["TurnEnded"]["outcome"], "completed");
    assert_eq!(facts.as_array().unwrap().len(), 3);

    // A new turn seals the previous one. Only references in the new
    // root count, even though all previous roots remain in the database.
    put("agentHost:turns:000000000002", vec![4; 32]);
    let next = blob(6, [bytes(1, b"again"), ms(25, now)].concat());
    let next_turn = |n, status| {
        let run = [bytes(1, b"resumed"), ms(2, status), ms(4, now + 30)].concat();
        let turn = [bytes(1, &next), bytes(3, b"original"), bytes(17, &run)].concat();
        blob(n, bytes(1, &turn));
    };
    next_turn(7, 1);
    root_at(8, [2, 3], 7);
    use agent_hud_agents::transcript::{items, native::Source};
    let path = folder.join("session.sqlite");
    let Source::Database(read) = items::for_path("cursor", &path).native.source else {
        panic!()
    };
    let tail = read(&path, &id, None, 1).unwrap();
    assert!(tail.complete && tail.earlier);
    assert_eq!(tail.lines.len(), 1);
    assert_eq!(tail.lines[0].1["turnId"], "resumed");
    assert!(tail.lines[0].1["outcome"].is_null());
    let older = read(&path, &id, Some(0), 1).unwrap();
    assert!(!older.complete && !older.earlier);
    assert_eq!(older.lines[0].1["turnId"], "turn-id");
    assert_eq!(older.lines[0].1["turnMessages"][1]["content"], "Hello");
    for (n, status, outcome) in [(9, 3, "failed"), (11, 4, "interrupted")] {
        next_turn(n, status);
        root_at(n + 1, [2, 3], n);
        let latest = read(&path, &id, Some(older.next), 1).unwrap();
        assert_eq!(latest.lines[0].1["outcome"], outcome);
    }
    assert!(read(&path, "cursor:another", None, 1).is_err());
}

fn list(core: &mut AgentHudCore) -> Vec<Value> {
    core.request("refresh", json!({})).unwrap();
    for _ in 0..8 {
        if core.reads.pending.is_empty() {
            break;
        }
        core.request("snapshot", json!({})).unwrap();
    }
    core.request("sessions", json!({"scope":"all"})).unwrap()["items"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn grok_build_migrates_a_cursor_header_without_renaming_its_hook_session() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state.vscdb");
    let db = Connection::open(&state).unwrap();
    db.execute_batch("CREATE TABLE composerHeaders(composerId TEXT PRIMARY KEY,value TEXT)")
        .unwrap();
    let now = chrono::Utc::now().timestamp_millis();
    let old = json!({"name":"Before migration","createdAt":now-1000});
    db.execute(
        "INSERT INTO composerHeaders VALUES(?1,?2)",
        [ID, &old.to_string()],
    )
    .unwrap();
    let host = root.path().join("agent-host-daemon");
    let sessions = host.join("sessions");
    let folder = sessions.join(ID);
    fs::create_dir_all(&folder).unwrap();
    let mut core = AgentHudCore::new(
        vec![
            SourceRoot {
                provider: "cursor",
                path: state,
            },
            SourceRoot {
                provider: "cursor",
                path: sessions,
            },
        ],
        root.path().join("hud"),
    );
    assert_eq!(list(&mut core)[0]["title"], "Before migration");
    let project = root.path().join("repo_2.0 beta");
    let encoded =
        agent_hud_agents::grok::build::project_directory(project.to_str().unwrap()).unwrap();
    assert!(encoded.ends_with("-repo-2-0-beta"));
    let transcript = host
        .join("projects")
        .join(encoded)
        .join("agent-transcripts")
        .join(ID);
    fs::create_dir_all(&transcript).unwrap();
    let line = |role: &str, words: &str| {
        json!({"role":role,"message":{"content":[{"type":"text","text":words}]}}).to_string() + "\n"
    };
    fs::write(
        transcript.join(format!("{ID}.jsonl")),
        line("user", "Some question")
            + &line("assistant", "A reply")
            + "{\"type\":\"turn_ended\",\"status\":\"success\"}\n",
    )
    .unwrap();
    let meta = json!({"schemaVersion":1,"sessionId":ID,"origin":"migrated-from-renderer-cas","workspacePaths":[project],"title":"After migration","updatedAtMs":now,"isArchived":false});
    fs::write(folder.join("meta.json"), meta.to_string()).unwrap();
    let listed = list(&mut core);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["clientId"], "grok-build", "{listed:?}");
    assert_eq!(listed[0]["title"], "After migration");
    assert_eq!(listed[0]["id"], format!("cursor:{ID}"));
    let detail = core
        .request(
            "session_detail",
            json!({"id":format!("cursor:{ID}"),"messageTail":true}),
        )
        .unwrap();
    assert_eq!(detail["messages"][0]["text"], "Some question", "{detail}");
    assert_eq!(detail["messages"][1]["text"], "A reply");
    db.execute(
        "UPDATE composerHeaders SET value=?1",
        [json!({"name":"Stale renderer","createdAt":now}).to_string()],
    )
    .unwrap();
    assert_eq!(list(&mut core)[0]["title"], "After migration");

    let set = |core: &mut AgentHudCore, id, enabled| {
        core.request("set_provider", json!({"id":id,"enabled":enabled}))
            .unwrap();
    };
    set(&mut core, "cursor", false);
    assert_eq!(list(&mut core)[0]["clientId"], "grok-build");
    set(&mut core, "grok-build", false);
    set(&mut core, "grok-cli", false);
    assert!(list(&mut core).is_empty());
    assert!(core.client_on("grok-bot"));
    set(&mut core, "grok-build", true);
    set(&mut core, "grok-cli", true);
    assert!(!core.client_on("cursor"));
    assert_eq!(list(&mut core)[0]["id"], format!("cursor:{ID}"));
}

#[test]
fn grok_cli_processes_can_reuse_event_numbers_in_one_history() {
    use std::io::Write;
    let root = tempfile::tempdir().unwrap();
    let sessions = root.path().join("sessions");
    let folder = sessions.join("project").join(ID);
    fs::create_dir_all(&folder).unwrap();
    let mut file = fs::File::create(folder.join("updates.jsonl")).unwrap();
    let mut core = AgentHudCore::new(
        vec![SourceRoot {
            provider: "grok-cli",
            path: sessions,
        }],
        root.path().join("hud"),
    );
    let mut at = chrono::Utc::now().timestamp_micros() - 1_000_000;
    let mut expected = Vec::new();
    // The terminal wrote event 4 as its first answer. On resume, the
    // second process used 4 for a prompt. The terminal stayed open.
    for (prompt, reply, done, words) in [
        (2, 4, 8, "First"),
        (4, 6, 10, "From HUD"),
        (9, 11, 15, "From terminal"),
    ] {
        for (number, update) in [
            (
                prompt,
                json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":words}}),
            ),
            (
                reply,
                json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"OK"}}),
            ),
            (
                done,
                json!({"sessionUpdate":"turn_completed","stop_reason":"end_turn"}),
            ),
        ] {
            at += 10_000;
            let line = json!({"timestamp_us":at,"method":"session/update","params":{
                "sessionId":ID,"_meta":{"eventId":format!("{ID}-{number}"),"agentTimestampMs":at/1000},
                "update":update
            }});
            writeln!(file, "{line}").unwrap();
        }
        expected.extend([words, "OK"]);
        let listed = list(&mut core);
        assert_eq!(listed.len(), 1);
        let address = agent_hud_agents::grok::acp::session(ID);
        assert_eq!(listed[0]["id"], address);
        let detail = core
            .request("session_detail", json!({"id":address,"messageTail":true}))
            .unwrap();
        let rows = detail["messages"].as_array().unwrap();
        assert_eq!(
            rows.iter()
                .map(|m| m["text"].as_str().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        let distinct = rows
            .iter()
            .map(|m| m["id"].as_str().unwrap())
            .collect::<HashSet<_>>();
        assert_eq!(distinct.len(), rows.len());
    }
}

#[test]
fn grok_build_reads_the_current_prompt_without_an_exported_transcript() {
    let root = tempfile::tempdir().unwrap();
    let sessions = root.path().join("agent-host-daemon/sessions");
    let folder = sessions.join(ID);
    fs::create_dir_all(&folder).unwrap();
    let now = chrono::Utc::now().timestamp_millis();
    let meta = json!({"schemaVersion":1,"sessionId":ID,"origin":"host-native","workspacePaths":[root.path()],"title":"Native","updatedAtMs":now});
    fs::write(folder.join("meta.json"), meta.to_string()).unwrap();
    let db = Connection::open(folder.join("session.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE ItemTable (key TEXT PRIMARY KEY, value TEXT);
        CREATE TABLE cursorDiskKV (key TEXT PRIMARY KEY, value BLOB);",
    )
    .unwrap();
    let manifest = json!({"sessionId":ID, "manifestVersion":2, "listHeads":{"prompt":2}});
    db.execute(
        "INSERT INTO ItemTable VALUES ('agentHost:sessionManifest',?1)",
        [manifest.to_string()],
    )
    .unwrap();
    for (pos, value) in [
        json!({"role":"user","content":[
            {"type":"text","text":"<context>workspace context</context>"},
            {"type":"text","text":"<timestamp>today</timestamp>\n<message_address>t0u</message_address>\n<user_query>\nFirst question\n</user_query>"}]}),
        json!({"role":"assistant","content":[{"type":"reasoning","signature":"private"},{"type":"text","text":"Native answer"}]}),
        json!({"role":"assistant","content":[{"type":"text","text":"old revision"}]}),
    ].into_iter().enumerate() {
        let key = format!("agentHost:prompt:{pos:012}");
        let hash = vec![0xab, pos as u8];
        db.execute("INSERT INTO cursorDiskKV VALUES (?1,?2)",rusqlite::params![key,hash]).unwrap();
        let blob = format!("agentKv:blob:ab{pos:02x}");
        db.execute("INSERT INTO cursorDiskKV VALUES (?1,?2)",rusqlite::params![blob, value.to_string().as_bytes()]).unwrap();
    }
    let mut core = AgentHudCore::new(
        vec![SourceRoot {
            provider: "cursor",
            path: sessions,
        }],
        root.path().join("hud"),
    );
    assert_eq!(list(&mut core)[0]["clientId"], "grok-build");
    let id = format!("cursor:{ID}");
    let detail = core
        .request("session_detail", json!({"id":id,"messageTail":true}))
        .unwrap();
    assert_eq!(detail["messages"][0]["text"], "First question", "{detail}");
    assert_eq!(detail["messages"][1]["text"], "Native answer");
    assert_eq!(detail["messages"].as_array().unwrap().len(), 2);
    assert!(!detail.to_string().contains("workspace context"));
    let path = folder.join("session.sqlite");
    use agent_hud_agents::transcript::{items, native::Source};
    let Source::Database(read) = items::for_path("cursor", &path).native.source else {
        panic!()
    };
    let first = read(&path, &id, Some(0), 1).unwrap();
    assert_eq!(first.next, 1);
    assert!(!first.complete && !first.earlier);
    let last = read(&path, &id, None, 1).unwrap();
    assert_eq!(last.lines[0].0, 1);
    assert!(last.complete && last.earlier);
    assert!(read(&path, "cursor:another", None, 10).is_err());
}
