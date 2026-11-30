use super::*;

#[test]
fn wiscode_usage_reaches_native_sessions_once_across_refresh_and_restart() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("sessions");
    fs::create_dir_all(&root).unwrap();
    let path = root.join("0123456789abcdef0123456789abcdef01234567.jsonl.wiscode-visible.jsonl");
    let app = temp.path().join("app");
    let session = "a95e00f4-5330-49f8-8cb7-55b0660db38c";
    let task = "native-f430678b";
    let at = |seconds| (Utc::now() - chrono::Duration::seconds(seconds)).to_rfc3339();
    let started = json!({"type":"runtime.turn","phase":"started","provider":"codex",
        "logicalSessionId":session,"clientTaskId":task,"generation":1,"sequence":1,"occurredAt":at(5)});
    let usage = json!({"type":"runtime.token","provider":"codex","logicalSessionId":session,
        "generation":1,"sequence":2,"occurredAt":at(4),
        "turnRef":{"logicalSessionId":session,"generation":1,"clientTaskId":task},
        "usage":{"inputTokens":66533,"outputTokens":273,"cachedInputTokens":33152,
            "cacheCreationInputTokens":0,"totalTokens":66806}});
    let completed = json!({"type":"runtime.turn","phase":"completed","provider":"codex",
        "logicalSessionId":session,"clientTaskId":task,"generation":1,"sequence":3,"occurredAt":at(3)});
    fs::write(&path, format!("{started}\n")).unwrap();
    let create = || {
        AgentHudCore::new(
            vec![SourceRoot {
                path: root.clone(),
                provider: "wiscode",
            }],
            app.clone(),
        )
    };
    let read = |core: &mut AgentHudCore| {
        let snapshot = core.request("refresh", json!({})).unwrap();
        snapshot["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == format!("wiscode:{session}"))
            .unwrap()
            .clone()
    };
    let mut core = create();
    assert_eq!(read(&mut core)["usageAvailable"], false);
    let user = json!({"type":"runtime.content","role":"user","mode":"replace","provider":"codex",
        "sourceEventVariant":"runtime.content:user:0","generation":1,"sequence":4,"occurredAt":at(2),
        "logicalSessionId":session,"turnRef":{"logicalSessionId":session,"generation":1,"clientTaskId":task},
        "blocks":[{"type":"text","text":"Synthetic question"},{"type":"file","text":"Attachment marker"}]});
    let assistant = json!({"type":"runtime.content","role":"assistant","mode":"replace","provider":"codex",
        "sourceEventVariant":"runtime.content:assistant:turn.completed:0","generation":1,"sequence":5,
        "occurredAt":at(1),"logicalSessionId":session,"isFinal":true,"content":"Synthetic final",
        "turnRef":{"logicalSessionId":session,"generation":1,"clientTaskId":task}});
    let mut streaming = assistant.clone();
    streaming["mode"] = json!("append");
    streaming["content"] = json!("Streaming marker");
    let mut foreign = assistant.clone();
    foreign["turnRef"]["logicalSessionId"] = json!("75fc7e65-29ce-4ad9-9f39-a31ffa9433c0");
    foreign["content"] = json!("Foreign marker");
    fs::write(
        &path,
        format!("{started}\n{usage}\n{usage}\n{completed}\n{user}\n{streaming}\n{foreign}\n{assistant}\n"),
    )
    .unwrap();
    let check = |row: &Value| {
        assert_eq!(row["usageAvailable"], true);
        assert_eq!(row["usage"]["input"], 33_381);
        assert_eq!(row["usage"]["cacheRead"], 33_152);
        assert_eq!(row["tokens"], 66_806);
    };
    check(&read(&mut core));
    check(&read(&mut core));
    let id = format!("wiscode:{session}");
    let summary = core.request("session_detail", json!({"id":id})).unwrap();
    assert_eq!(summary["messages"], json!([]));
    let page = core
        .request(
            "session_detail",
            json!({"id":id,"readWisCodeMessages":true}),
        )
        .unwrap();
    let words = page["messages"].as_array().unwrap();
    assert_eq!(words.len(), 2);
    assert_eq!(words[0]["text"], "Synthetic question");
    assert_eq!(words[1]["text"], "Synthetic final");
    assert_eq!(words[1]["turnId"], format!("1:{task}"));
    drop(core);
    check(&read(&mut create()));
}
