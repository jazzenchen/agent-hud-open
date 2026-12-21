//! Exercise the same desktop subscription across the driver and core owners.
#![cfg(all(unix, feature = "fixtures"))]
use agent_hud_core::{AgentHudCore, SourceRoot};
use agent_hud_platform::{delivery::*, standard_plugins};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

#[test]
fn only_effective_actions_reach_the_session_subscriber() {
    let fixture = fixtures::StartFixture::new();
    let home = fixture.home();
    let id = fixtures::SESSION;
    let root = home.join(".codex/sessions");
    fs::create_dir_all(&root).unwrap();
    let time = "2026-01-01T00:00:00Z";
    let lines = [
        json!({"timestamp":time,"type":"session_meta","payload":{"id":id,"cwd":"/w","originator":"codex_cli_rs","source":"cli"}}),
        json!({"timestamp":time,"type":"event_msg","payload":{"type":"user_message","message":"hidden"}}),
    ];
    fs::write(
        root.join(format!("rollout-{id}.jsonl")),
        lines.map(|line| format!("{line}\n")).concat(),
    )
    .unwrap();
    let mut core = AgentHudCore::new(
        vec![SourceRoot {
            path: root,
            provider: "codex",
        }],
        home.join("app"),
    );
    core.request("refresh", json!({})).unwrap();
    let base = home.join(".agent-hud");
    let plugin = base.join("plugins/log");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(base.join("enabled-plugins.json"), r#"{"log":[]}"#).unwrap();
    let handler = json!([{"type":"command","command":"./record"}]);
    let manifest = json!({"name":"log","hooks":{
        "session.taken_over":handler,"session.returned":handler,"session.archived":handler
    }});
    fs::write(plugin.join("plugin.json"), manifest.to_string()).unwrap();
    let script = plugin.join("record");
    fs::write(&script, "#!/bin/sh\n/bin/cat >> events.jsonl\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    standard_plugins::install(&mut core, &home);
    let clients = LocalClients::new(
        LocalClientPaths {
            claude_channel: fixture.root.join("channel"),
            receipts: fixture.receipts(),
            codex_data: fixture.config().codex_data,
        },
        vec![],
    )
    .unwrap();
    let drivers = SessionDrivers::new(&clients, &fixture.starts());
    let session = SessionRef::new(id);
    assert!(drivers.take(Provider::DeepSeek, &session).1.is_none());
    let provider = Provider::Codex;
    drivers.release(provider, id).unwrap();
    for _ in 0..2 {
        assert_eq!(drivers.take(provider, &session).0, Came::Done);
    }
    assert_eq!(drivers.let_go(provider, id).0, Came::Done);
    drivers.release(provider, id).unwrap();
    assert_eq!(drivers.take(provider, &session).0, Came::Done);
    // SessionActions saves the archive before it hands the session back.
    core.request(
        "archive_sessions",
        json!({"hereOnly":true,"sessions":[{"source":"codex","id":id}]}),
    )
    .unwrap();
    assert!(drivers.put_down("codex", id));
    assert!(drivers.put_down("codex", id));
    let mut lines = String::new();
    for _ in 0..250 {
        lines = fs::read_to_string(plugin.join("events.jsonl")).unwrap_or_default();
        if lines.ends_with('\n') && lines.lines().count() >= 5 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let events: Vec<Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        events
            .iter()
            .map(|e| e["type"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "session.taken_over",
            "session.returned",
            "session.taken_over",
            "session.archived",
            "session.returned"
        ],
        "{lines}"
    );
    for event in events {
        assert_eq!(event["session_id"], format!("codex:{id}"));
        assert_eq!(event["native_session_id"], id);
        assert_eq!(event["agent"]["id"], "codex");
    }
    assert!(!lines.contains("hidden"));
}
