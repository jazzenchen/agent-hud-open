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
fn trae_cn_real_credits_and_aggregate_marker_reach_the_turns_and_correct_on_replay() {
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
    let record = |input: u64, output: u64, credits: f64, state: &str| {
        json!({"source":"trae-cn","id":id.as_str(),"model":"Auto","modelDisclosed":false,
               "key":"trae-usage:auto1","at":now - 2_000,
               "input":input,"output":output,"read":0,"write":0,
               "credits":credits,"aggregate":true,"state":state})
    };
    // The running reading reaches the turn with its real credits.
    core.ingest_account_sessions(&[record(2_100_000, 12_500, 12.07, "running")])
        .unwrap();
    let running = core.request("session_detail", json!({"id": id})).unwrap();
    let turns = running["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0]["aggregate"], true);
    assert_eq!(turns[0]["credits"]["amount"], 12.07);
    assert_eq!(turns[0]["credits"]["text"], "12.07");

    // The finalized reading replaces the same event key: the turn's tokens
    // and real credits move to their authoritative values, with no second
    // turn and no doubled credits.
    core.ingest_account_sessions(&[record(2_500_000, 15_000, 15.1, "final")])
        .unwrap();
    let detail = core.request("session_detail", json!({"id": id})).unwrap();
    let turns = detail["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0]["input"], 2_500_000);
    assert_eq!(turns[0]["output"], 15_000);
    assert_eq!(turns[0]["credits"]["amount"], 15.1);
    assert_eq!(turns[0]["credits"]["text"], "15.10");
    assert_eq!(turns[0]["aggregate"], true);
    // Replaying the same finalized reading again changes nothing.
    core.ingest_account_sessions(&[record(2_500_000, 15_000, 15.1, "final")])
        .unwrap();
    let again = core.request("session_detail", json!({"id": id})).unwrap();
    assert_eq!(again["turns"][0]["credits"]["amount"], 15.1);
    assert_eq!(again["turns"][0]["input"], 2_500_000);
    assert!(again["turns"][0]["context"].is_null());
    assert!(again["turns"][0]["callCount"].is_null());
    assert!(again["contextTokens"].is_null());
    assert_eq!(again["calls"], json!([]));
    assert!(again["callsTotal"].is_null());
    let picked = core
        .request(
            "session_detail",
            json!({"id":id,"turn":again["turns"][0]["id"]}),
        )
        .unwrap();
    assert_eq!(picked["turnCalls"]["calls"][0]["aggregate"], true);
    assert!(picked["turnCalls"]["calls"][0]["context"].is_null());
    assert!(picked["turnCalls"]["summary"].is_null());
    let range = json!({"from":crate::iso(now - 86_400_000), "to":crate::iso(now + 1000),
        "providers":["trae-cn"], "models":["trae-cn-model:Auto"],"timeZone":"Asia/Shanghai"});
    let stats = core.request("statistics", range.clone()).unwrap();
    let meter = &stats["providers"][0]["turnMeter"];
    assert_eq!(meter["credits"], 15.1);
    assert_eq!(meter["models"]["trae-cn-model:Auto"], 1);
    assert_eq!(meter["known"], 1);
    assert_eq!(meter["running"], 0);
    let mut outside = range.clone();
    outside["models"] = json!(["trae-cn-model:unrelated"]);
    let excluded = core.request("statistics", outside).unwrap();
    assert!(excluded["providers"][0]["turnMeter"]["credits"].is_null());

    // A named TRAE receipt keeps its own provider and does not remap Auto.
    // Cache writes belong in the prompt denominator, output does not.
    let mut named = record(120, 30, 2.0, "final");
    named["key"] = json!("trae-usage:named2");
    named["at"] = json!(now - 1_000);
    named["model"] = json!("DeepSeek-V4.1-Flash");
    named["modelDisclosed"] = json!(true);
    named["read"] = json!(60);
    named["write"] = json!(20);
    for _ in 0..2 {
        core.ingest_account_sessions(std::slice::from_ref(&named))
            .unwrap();
    }
    let mut incomplete = named.clone();
    incomplete.as_object_mut().unwrap().remove("read");
    core.ingest_account_sessions(&[incomplete]).unwrap();
    let detail = core.request("session_detail", json!({"id":id})).unwrap();
    assert_eq!(detail["usage"]["total"], 2_500_000 + 15_000 + 230);
    assert_eq!(detail["cacheHitRate"], 60.0 / (2_500_000.0 + 200.0));
    assert!(detail["contextFill"].is_null());
    assert!(detail["contextWindow"].is_null());
    assert!(detail["sessionUsage"]["contextTokens"].is_null());
    assert!(detail["turns"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["context"].is_null()));
    let name = "trae-cn-model:DeepSeek-V4.1-Flash";
    let mut both = range.clone();
    both["models"] = json!(["trae-cn-model:Auto", name]);
    let stats = core.request("statistics", both.clone()).unwrap();
    let meter = &stats["providers"][0]["turnMeter"];
    assert_eq!(meter["turns"], 2);
    assert_eq!(meter["models"][name], 1);
    assert_eq!(meter["models"]["trae-cn-model:Auto"], 1);
    assert_eq!(meter["credits"], 17.1);
    both["models"] = json!([name]);
    both["tokenKinds"] = json!(["input", "output", "cacheWrite"]);
    let named = core.request("statistics", both).unwrap();
    assert_eq!(named["totals"]["selectedTokens"], 170);
    assert_eq!(named["totals"]["tokens"]["cacheRead"], 60);
    assert_eq!(named["totals"]["tokens"]["cacheWrite"], 20);
    assert_eq!(named["providers"][0]["turnMeter"]["credits"], 2.0);
    assert_eq!(
        core.request("statistics", range).unwrap()["providers"][0]["turnMeter"]["credits"],
        15.1
    );
}

#[test]
fn trae_cn_credit_summary_covers_the_whole_session_beyond_the_newest_two_hundred_turns() {
    let home = tempfile::tempdir().unwrap();
    let now = Utc::now().timestamp_millis();
    let mut core = AgentHudCore::new(vec![], home.path().join("app"));
    let session = |n: u32| format!("trae-cn:{:024x}", n);
    for n in 1..=4u32 {
        core.ingest_hook_events(vec![agent_hud_agents::HookEvent {
            source: "trae-cn".into(),
            session_id: session(n),
            at_ms: now,
            kind: "completion".into(),
            data: json!({"turnId":format!("synthetic-turn-{n}"),"message":"done","title":"Synthetic TRAE CN title","workspace":"/synthetic/project"}),
        }]);
    }
    let record = |n: u32, i: u32, credits: Option<f64>| {
        let mut value = json!({
            "source":"trae-cn","id":session(n),"model":"Auto","modelDisclosed":false,
            "key":format!("trae-usage:s{n}-{i}"),"at":now - 300_000 + i as i64 * 10,
            "input":10,"output":5,"read":0,"write":0,"aggregate":true,"state":"final"
        });
        if let Some(credits) = credits {
            value["credits"] = json!(credits);
        }
        value
    };
    // A: 205 metered turns. The 204 paid ones cost 1.5 each; the last is a
    // real zero. The newest-200 list alone would sum 298.5, not 306.
    let mut a = (0..205u32)
        .map(|i| record(1, i, Some(if i == 204 { 0.0 } else { 1.5 })))
        .collect::<Vec<_>>();
    // B: two known credits and one missing (partial, a lower bound).
    a.extend([
        record(2, 0, Some(2.5)),
        record(2, 1, Some(1.0)),
        record(2, 2, None),
    ]);
    // C: real zeros are known values, not unknown.
    a.extend([record(3, 0, Some(0.0)), record(3, 1, Some(0.0))]);
    // D: nothing reported is unknown, never zero.
    a.extend([record(4, 0, None), record(4, 1, None)]);
    core.ingest_account_sessions(&a).unwrap();

    let full = core
        .request("session_detail", json!({"id": session(1)}))
        .unwrap();
    assert_eq!(full["turns"].as_array().unwrap().len(), 200);
    assert_eq!(full["turnCount"], 205);
    let meter = &full["turnMeter"];
    assert_eq!(meter["turns"], 205);
    assert_eq!(meter["known"], 205);
    assert_eq!(meter["credits"], 306.0);
    let visible = full["turns"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|turn| turn["credits"]["amount"].as_f64())
        .sum::<f64>();
    assert_eq!(visible, 298.5, "the kept list stays the newest 200 only");

    let partial = core
        .request("session_detail", json!({"id": session(2)}))
        .unwrap();
    assert_eq!(partial["turnMeter"]["turns"], 3);
    assert_eq!(partial["turnMeter"]["known"], 2);
    assert_eq!(partial["turnMeter"]["credits"], 3.5);
    assert!(partial["turns"][2].get("credits").is_none());

    let zero = core
        .request("session_detail", json!({"id": session(3)}))
        .unwrap();
    assert_eq!(zero["turnMeter"]["turns"], 2);
    assert_eq!(zero["turnMeter"]["known"], 2);
    assert_eq!(zero["turnMeter"]["credits"], 0.0);

    let missing = core
        .request("session_detail", json!({"id": session(4)}))
        .unwrap();
    assert_eq!(missing["turnMeter"]["turns"], 2);
    assert_eq!(missing["turnMeter"]["known"], 0);
    assert!(missing["turnMeter"]["credits"].is_null());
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
