//! Kimi Code's logs.
use super::*;

/// Whether Agent HUD may open a session over ACP takes more than its hooks
/// (`agents::acp::standing`): its row says when its latest prompt came and
/// when the desktop app last marked one, as the log grows and after a
/// restart alike.
#[test]
fn a_sessions_row_says_when_its_latest_prompts_came() {
    let temp = tempfile::tempdir().unwrap();
    let sessions = temp.path().join(".kimi-code/sessions");
    let log = sessions.join("wd_app_1/session_9f2a/agents/main/wire.jsonl");
    fs::create_dir_all(log.parent().unwrap()).unwrap(); // plain directory
    let open = || {
        let root = SourceRoot {
            path: sessions.clone(),
            provider: "kimi",
        };
        AgentHudCore::new(vec![root], temp.path().join("app"))
    };
    let row = |core: &mut AgentHudCore| {
        let snapshot = core.request("refresh", json!({})).unwrap();
        snapshot["sessions"][0]["prompted"].clone()
    };
    let now = Utc::now().timestamp_millis();
    let (mut core, mut written) = (open(), String::new());
    let mut prompt = |marked: bool, time: i64| {
        let metadata = marked.then(|| json!({"source":"kimi_code_composer"}));
        let line = json!({"type":"turn.prompt","agentId":"main","input":[{"type":"text","text":"next"}],"origin":{"kind":"user","clientMetadata":metadata},"turnId":0,"time":time});
        written += &format!("{line}\n");
        fs::write(&log, &written).unwrap();
    };
    for (marked, time, desktop_at) in [
        (false, now - 3_000, None),
        (true, now - 2_000, Some(now - 2_000)),
        (false, now - 1_000, Some(now - 2_000)),
    ] {
        prompt(marked, time);
        let expected = json!({"at":time,"desktopAt":desktop_at});
        assert_eq!(row(&mut core), expected);
        assert_eq!(row(&mut open()), expected, "another run");
    }
}

/// What a stop hook's event says for its message's sake alone
/// (`platform::hooks::completion`) changes no session, with a log or none.
#[test]
fn what_a_stop_says_for_its_message_is_in_no_row() {
    let at = Utc::now().timestamp_millis() - 1_000;
    let rows = |extra: &Value| {
        let temp = tempfile::tempdir().unwrap();
        let sessions = temp.path().join("sessions");
        let log = sessions.join("wd_app_1/session_9f2a/agents/main/wire.jsonl");
        fs::create_dir_all(log.parent().unwrap()).unwrap(); // plain directory
        let prompt = json!({"type":"turn.prompt","agentId":"main","input":[{"type":"text","text":"next"}],"origin":{"kind":"user"},"turnId":0,"time":at - 1_000});
        fs::write(&log, format!("{prompt}\n")).unwrap();
        let root = SourceRoot {
            path: sessions,
            provider: "kimi",
        };
        let mut core = AgentHudCore::new(vec![root], temp.path().join("app"));
        core.request("refresh", json!({})).unwrap();
        let stop = |session: &str| {
            let mut data = json!({"turnId":"stop-1","stopHookActive":false,"pids":[7]});
            let fields = data.as_object_mut().unwrap();
            fields.extend(extra.as_object().unwrap().clone());
            agent_hud_agents::HookEvent {
                source: "kimi".into(),
                session_id: session.into(),
                at_ms: at,
                kind: "completion".into(),
                data,
            }
        };
        core.ingest_hook_events(vec![
            stop("kimi:session_9f2a:main"),
            stop("kimi:session_none:main"),
        ]);
        let mut snapshot = core.request("snapshot", json!({})).unwrap();
        let mut rows = snapshot["sessions"].take();
        for row in rows.as_array_mut().unwrap() {
            row["logPath"] = Value::Null;
        }
        rows
    };
    let plain = rows(&json!({}));
    assert_eq!(plain.as_array().unwrap().len(), 2, "{plain}");
    assert!(plain.to_string().contains("\"pids\":[7]"), "{plain}");
    for helper in [true, false] {
        let extra = json!({"underAcpHelper":helper,"stopId":"a"});
        assert_eq!(rows(&extra), plain);
    }
}
