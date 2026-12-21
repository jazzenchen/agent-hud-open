//! The plugin may report an answer on stdout. Only the host can decide.
#![cfg(unix)]
use agent_hud_core::AgentHudCore;
use agent_hud_platform::standard_plugins;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

#[test]
fn command_output_cannot_answer_and_only_granted_plugins_see_details() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let base = home.join(".agent-hud");
    for (name, permissions) in [("meta", json!([])), ("full", json!(["content"]))] {
        let folder = base.join("plugins").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("plugin.json"),
            json!({"name":name,"permissions":permissions,
            "hooks":{"session.request.*":[{"type":"command","command":"./hook"}]}})
            .to_string(),
        )
        .unwrap();
        let file = folder.join("hook");
        fs::write(
            &file,
            r#"#!/bin/sh
echo '{"request_id":"q","decision":"allow"}'
/bin/cat >> events.jsonl
"#,
        )
        .unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fs::write(
        base.join("enabled-plugins.json"),
        r#"{"meta":[],"full":["content"]}"#,
    )
    .unwrap();
    let mut core = AgentHudCore::new(vec![], home.join("app"));
    standard_plugins::install(&mut core, home);
    let capabilities: Value =
        serde_json::from_slice(&fs::read(base.join("capabilities.json")).unwrap()).unwrap();
    for event in ["session.request.opened", "session.request.closed"] {
        assert!(capabilities["events"]
            .as_array()
            .unwrap()
            .contains(&json!(event)));
    }
    let read = |name: &str, n: usize| {
        let path = base.join(format!("plugins/{name}/events.jsonl"));
        for _ in 0..200 {
            let lines = fs::read_to_string(&path).unwrap_or_default();
            if lines.ends_with('\n') && lines.lines().count() >= n {
                return serde_json::from_str::<Value>(lines.lines().nth(n - 1).unwrap()).unwrap();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("missing event {n} for {name}");
    };
    let requests = core.requests();
    let ticket = requests
        .register_native(
            "q".into(),
            json!({"source":"claude","sessionId":"s",
        "kind":"permission","toolName":"Bash","detail":"echo secret"}),
            1,
        )
        .unwrap();
    let full = read("full", 1);
    let meta = read("meta", 1);
    assert_eq!(meta["type"], "session.request.opened");
    assert_eq!(full["event_id"], meta["event_id"]);
    assert_eq!(full["request"]["detail"], "echo secret");
    assert!(meta.get("request").is_none());
    assert!(ticket.response.try_recv().is_err());
    core.request(
        "answer_request",
        json!({"id":"q","decision":"deny","answeredBy":"phone"}),
    )
    .unwrap();
    assert_eq!(
        ticket.response.try_recv().unwrap(),
        Some(json!({"kind":"deny"}))
    );
    let close = read("meta", 2);
    assert_eq!(close, read("full", 2));
    assert_eq!(close["type"], "session.request.closed");
    assert_eq!(close["request_id"], meta["request_id"]);
    assert_eq!(close["answered_by"], "phone");
    assert_eq!(close["decision"], "deny");
}
