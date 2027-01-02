//! WorkBuddy: ceilings, metering and account session records.
use super::*;

#[test]
fn workbuddy_ceilings_metering_and_account_session_records() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let wb_home = home.join(".workbuddy");
    let wb_projects = wb_home.join("projects");
    fs::create_dir_all(&wb_projects).unwrap();

    let db_path = wb_home.join("workbuddy.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(
        "CREATE TABLE sessions (id TEXT PRIMARY KEY, custom_title TEXT, title TEXT);
         CREATE TABLE session_usage (session_id TEXT PRIMARY KEY, used INTEGER, size INTEGER, credit_json TEXT);",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO sessions(id, custom_title, title) VALUES (?1, ?2, ?3)",
        ["wb_1", "Sidebar Renamed Session", "Generated Title"],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO session_usage(session_id, used, size, credit_json) VALUES (?1, ?2, ?3, ?4)",
        ("wb_1", 25000i64, 100000i64, r#"{"entry_a": 12.5}"#),
    )
    .unwrap();
    drop(conn);

    let now_ms = Utc::now().timestamp_millis();
    let transcript = wb_projects.join("wb_1.jsonl");
    fs::write(
        &transcript,
        format!(
            "{}\n{}\n",
            json!({
                "sessionId": "wb_1",
                "timestamp": now_ms - 5000,
                "type": "message",
                "role": "assistant",
                "status": "completed",
                "providerData": {
                    "model": "glm-5",
                    "messageId": "msg_1",
                    "usage": {
                        "input_tokens": 100,
                        "output_tokens": 50
                    }
                }
            }),
            json!({
                "sessionId": "wb_1",
                "timestamp": now_ms - 1000,
                "type": "message",
                "role": "assistant",
                "status": "incomplete",
                "providerData": {
                    "error": {
                        "status": 429,
                        "message": "当前套餐 5 小时用量已达上限，将于 2099-12-31 23:59:59 重置"
                    }
                }
            }),
        ),
    )
    .unwrap();

    let mut backend = AgentHudCore::new(
        vec![SourceRoot {
            path: wb_projects,
            provider: "workbuddy",
        }],
        home.join("app-data"),
    );
    backend.set_account_projection(AccountProjection {
        session_records: vec![json!({
            "source": "cursor",
            "id": "cursor-account:acct1:comp1",
            "title": "Cursor Dashboard Session",
            "model": "claude-3-7-sonnet",
            "key": "ev1:0",
            "at": now_ms - 2000,
            "input": 300,
            "output": 100,
            "read": 0,
            "write": 0,
            "parent": null,
            "archived": false,
        })],
        ..Default::default()
    });

    let snap = backend.request("snapshot", json!({})).unwrap();
    // 150 from WorkBuddy + 400 from Cursor account session = 550
    assert_eq!(snap["totals"]["total"], 550);
    let sessions = snap["sessions"].as_array().unwrap();
    let wb_session = sessions
        .iter()
        .find(|s| s["id"] == "workbuddy:wb_1")
        .expect("WorkBuddy session present");
    assert_eq!(wb_session["title"], "Sidebar Renamed Session");
    assert_eq!(wb_session["contextPercent"], 25.0);

    let cursor_session = sessions
        .iter()
        .find(|s| s["id"] == "cursor-account:acct1:comp1")
        .expect("Cursor account session present");
    assert_eq!(cursor_session["title"], "Cursor Dashboard Session");
    assert_eq!(cursor_session["tokens"], 400);

    let quotas = snap["quotas"].as_array().unwrap();
    assert_eq!(quotas.len(), 1);
    assert_eq!(quotas[0]["id"], "workbuddy:limit:glm-5:5h");
    assert_eq!(quotas[0]["name"], "glm-5 (WorkBuddy) · 5-hour usage limit");
    assert_eq!(quotas[0]["usedPercent"], 100.0);
    assert_eq!(quotas[0]["allModels"], false);
    assert_eq!(quotas[0]["windowDurationSeconds"], 18_000.0);
}

#[test]
fn trae_cn_two_turns_replay_without_doubling_and_feed_detail_and_filtered_statistics() {
    let home = tempfile::tempdir().unwrap();
    let native = "0102030405060708090a0b0c";
    let id = format!("trae-cn:{native}");
    let now = Utc::now().timestamp_millis();
    let mut core = AgentHudCore::new(vec![], home.path().join("app"));
    core.ingest_hook_events(vec![agent_hud_agents::HookEvent {
        source: "trae-cn".into(),
        session_id: id.clone(),
        at_ms: now,
        kind: "completion".into(),
        data: json!({"turnId":"synthetic-turn","message":"done","title":"Synthetic TRAE CN title","workspace":"/synthetic/project"}),
    }]);
    let record = |key: &str, at: i64, input: u64, output: u64, read: u64| {
        json!({"source":"trae-cn","id":id.as_str(),"model":"Unknown","key":key,"at":at,
               "input":input,"output":output,"read":read,"write":0})
    };
    let records = vec![
        record("trae-usage:u1", now - 2_000, 120, 30, 7),
        record("trae-usage:u2", now - 1_000, 240, 60, 13),
        // Not named by HUD hook evidence: refused even when shaped correctly.
        json!({"source":"trae-cn","id":"trae-cn:ffffffffffffffffffffffff","model":"Unknown",
               "key":"trae-usage:foreign","at":now - 500,"input":9_999,"output":0,"read":0,"write":0}),
    ];
    let total = |core: &mut AgentHudCore| {
        core.request("snapshot", json!({})).unwrap()["totals"]["total"]
            .as_u64()
            .unwrap()
    };
    core.set_account_projection(AccountProjection {
        session_records: records.clone(),
        ..Default::default()
    });
    assert_eq!(total(&mut core), 470);
    // The same session's two turns replayed into account ingestion keep one
    // event per message id; no turn or token is added twice.
    for _ in 0..3 {
        core.ingest_account_sessions(&records).unwrap();
        assert_eq!(total(&mut core), 470);
    }
    let detail = core.request("session_detail", json!({"id": id})).unwrap();
    assert_eq!(detail["usage"]["total"], 470);
    assert_eq!(detail["session"]["title"], "Synthetic TRAE CN title");
    assert_eq!(detail["session"]["cwd"], "/synthetic/project");
    let turns = detail["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 2);
    assert_eq!(
        turns
            .iter()
            .map(|t| t["input"].as_u64().unwrap())
            .sum::<u64>(),
        360
    );
    assert_eq!(
        turns
            .iter()
            .map(|t| t["cache"].as_u64().unwrap())
            .sum::<u64>(),
        20
    );
    // The metered session is in the actual list under its hook title and
    // project, with its hook evidence still present for delivery.
    let list = core
        .request("sessions", json!({"scope":"all","sources":["trae-cn"]}))
        .unwrap();
    assert_eq!(list["total"], 1);
    let row = &list["items"][0];
    assert_eq!(row["id"], id);
    assert_eq!(row["title"], "Synthetic TRAE CN title");
    assert_eq!(row["cwd"], "/synthetic/project");
    assert!(row["hooks"].is_object(), "{row:#}");
    let project = crate::projects::project_id(Some("/synthetic/project")).unwrap();
    assert!(
        list["projects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == &json!(project)),
        "{:#}",
        list["projects"]
    );
    let query = json!({
        "from": (Utc::now() - chrono::Duration::days(1)).to_rfc3339(),
        "to": (Utc::now() + chrono::Duration::minutes(1)).to_rfc3339(),
        "timeZone": "UTC",
        "tokenKinds": ["input", "output", "cacheRead", "cacheWrite"],
        "providers": ["trae-cn"],
    });
    let stats = core.request("statistics", query).unwrap();
    assert_eq!(stats["totals"]["selectedTokens"], 470);
    let providers = stats["providers"].as_array().unwrap();
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0]["id"], "trae-cn");
    assert_eq!(providers[0]["selectedTokens"], 470);
}

#[test]
fn an_unwritten_workbuddy_transcript_is_neither_counted_nor_listed() {
    let temp = tempfile::tempdir().unwrap();
    let projects = temp.path().join(".workbuddy/projects/folder");
    fs::create_dir_all(&projects).unwrap();
    let now_ms = Utc::now().timestamp_millis();
    fs::write(
        projects.join("wb_1.jsonl"),
        format!(
            "{}\n",
            json!({"sessionId": "wb_1", "timestamp": now_ms - 1000, "type": "message",
                "role": "user", "cwd": "/tmp/w", "content": [{"type": "input_text", "text": "hi"}]})
        ),
    )
    .unwrap();
    // A `-p` run that failed before it wrote a line.
    fs::write(projects.join("wb_empty.jsonl"), "").unwrap();
    let mut backend = AgentHudCore::new(
        vec![SourceRoot {
            path: temp.path().join(".workbuddy/projects"),
            provider: "workbuddy",
        }],
        temp.path().join("app-data"),
    );
    let snap = backend.request("snapshot", json!({})).unwrap();
    let provider = snap["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "workbuddy")
        .unwrap();
    assert_eq!(provider["sessions"], 1);
    let list = backend
        .request("sessions", json!({"scope": "all", "source": "workbuddy"}))
        .unwrap();
    let ids = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["workbuddy:wb_1"]);
}
