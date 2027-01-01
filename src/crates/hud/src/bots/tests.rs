use super::*;

#[test]
fn trae_cn_credit_badge_tracks_account_exhaustion_and_recovers() {
    let now = 1_800_000_000.0;
    let mut director = Director::new(now);
    let mut read = |key: &str, used: f64, reset: Value, status: &str| {
        let mut quotas = vec![
            json!({"vendor":"trae-cn","windowKey":format!("trae-cn:credits:{key}"),
            "accountExhausted":key == "empty","usedPercent":used,"resetAt":reset,"status":status}),
        ];
        if key == "subscription" {
            quotas.push(
                json!({"vendor":"trae-cn","windowKey":"trae-cn:credits:free",
                "usedPercent":12,"resetAt":null,"status":"normal"}),
            );
        }
        let snapshot =
            json!({"quotas":quotas,"billing":[],"providers":[],"approvals":[],"sessions":[]});
        director.read(&snapshot, now);
        let wire = director.wire();
        let marks = wire["directions"].as_object().unwrap();
        assert_eq!(marks.len(), 1);
        marks.values().next().unwrap()["state"]["badge"].clone()
    };
    let future = json!("2027-01-16T08:00:00Z");
    assert!(read("subscription", 99.99, future.clone(), "critical").is_null());
    assert!(read("subscription", 100.0, future.clone(), "critical").is_null());
    assert_eq!(read("empty", 100.0, future, "critical"), "limited");
    assert!(read("free", 0.0, Value::Null, "normal").is_null());
    assert_eq!(read("empty", 100.0, Value::Null, "critical"), "limited");
    assert!(read("empty", 100.0, Value::Null, "stale").is_null());
    assert!(read("empty", 100.0, json!("2027-01-14T08:00:00Z"), "critical").is_null());
}

#[test]
fn codex_question_returns_to_the_idle_mark_on_completion_and_relaunch() {
    use agent_hud_core::{AgentHudCore, SourceRoot};
    use std::{fs, io::Write};

    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".codex/sessions");
    fs::create_dir_all(&root).unwrap();
    let id = "11111111-1111-4111-8111-111111111111";
    let path = root.join(format!("rollout-a-{id}.jsonl"));
    let at = chrono::Utc::now().to_rfc3339();
    let now = time(&json!(at)).unwrap();
    let event = |payload: Value| json!({"timestamp":at,"type":"event_msg","payload":payload});
    let lines = [
        json!({"timestamp":at,"type":"session_meta","payload":{"timestamp":at,"id":id,"originator":"Codex Desktop","source":"vscode"}}),
        event(json!({"type":"task_started","turn_id":"t"})),
        event(json!({"type":"item_completed","turn_id":"t","item":{
            "type":"AgentMessage","id":"q","phase":"final_answer","delivery":"async",
            "questions":[{"title":"Which route?"}]
        }})),
        event(json!({"type":"agent_message","phase":"final_answer","message":"Done."})),
    ];
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(&path, text).unwrap();
    let open = || {
        let source = SourceRoot {
            path: root.clone(),
            provider: "codex",
        };
        AgentHudCore::new(vec![source], home.path().join("app"))
    };
    let snapshot = |core: &mut AgentHudCore| core.request("snapshot", json!({})).unwrap();
    let mut director = Director::new(now);
    let mut look = |view: &Value| {
        director.read(view, now);
        director.wire()["directions"]["openai"]["state"]["look"].clone()
    };
    let mut core = open();
    let waiting = snapshot(&mut core);
    assert_eq!(waiting["sessions"][0]["state"], "waiting");
    assert_eq!(look(&waiting), "question");

    let complete = event(json!({"type":"task_complete","turn_id":"t"}));
    writeln!(
        fs::OpenOptions::new().append(true).open(&path).unwrap(),
        "{complete}"
    )
    .unwrap();
    core.file_changes(Some([path].into()));
    let finished = snapshot(&mut core);
    drop(core);
    for mut view in [finished, snapshot(&mut open())] {
        assert_eq!(view["sessions"][0]["state"], "idle");
        assert_eq!(view["sessions"][0]["liveFacts"]["requests"], json!([]));
        assert_eq!(view["sessions"][0]["liveFacts"]["outcome"], "completed");
        assert_eq!(look(&view), "idle");

        // A different running session and an actual approval still take precedence.
        view["sessions"].as_array_mut().unwrap().push(json!({
            "id":"other","source":"codex","state":"running","updatedAt":at
        }));
        assert_eq!(look(&view), "plain");
        view["approvals"] = json!([{
            "id":"p","source":"codex","sessionId":"other","kind":"permission","createdAt":at
        }]);
        assert_eq!(look(&view), "permission");
    }
}

/// Numbers within 1e-9; everything else equal.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= 1e-9
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// director-cases.json holds steps the TypeScript MarkDirector took, with
/// what it published and when it would next change after each.
#[test]
fn directs_as_the_typescript_director_did() {
    let cases: Value = serde_json::from_str(include_str!("director-cases.json")).unwrap();
    let mut steps = 0;
    for case in cases["cases"].as_array().unwrap() {
        let mut director = Director::new(case["startedAt"].as_f64().unwrap());
        for (index, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let now = step["now"].as_f64().unwrap();
            if let Some(snapshot) = step.get("read") {
                director.read(snapshot, now);
            } else if let Some(keys) = step.get("looked") {
                let keys: Option<Vec<String>> = serde_json::from_value(keys.clone()).unwrap();
                director.looked(keys.as_deref(), now);
            } else {
                director.advance(now);
            }
            let place = format!("{} step {index}", case["name"]);
            let wire = director.wire();
            assert!(
                same(&wire, &step["wire"]),
                "{place}: published\n{wire}\nnot\n{}",
                step["wire"]
            );
            let next = director.next_change(now);
            assert!(
                same(&json!(next), &step["nextChange"]),
                "{place}: next change {next:?}, not {}",
                step["nextChange"]
            );
            steps += 1;
        }
    }
    assert!(steps >= 150);
}
