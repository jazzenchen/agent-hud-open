//! A dedicated process keeps the desktop dispatcher isolated from other senders.
#![cfg(unix)]
use agent_hud_core::AgentHudCore;
use agent_hud_platform::{delivery::*, standard_plugins};
use serde_json::{json, Value};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[test]
fn only_new_attempts_and_confirmed_outcomes_reach_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let base = home.join(".agent-hud");
    let plugin = base.join("plugins/record");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(base.join("enabled-plugins.json"), r#"{"record":[]}"#).unwrap();
    fs::write(plugin.join("plugin.json"),json!({"name":"record","hooks":{"session.message.*":[{"type":"command","command":"./record"}]}}).to_string()).unwrap();
    let script = plugin.join("record");
    fs::write(&script, "#!/bin/sh\n/bin/cat >> events.jsonl\n").unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o700)).unwrap();
    let mut core = AgentHudCore::new(vec![], home.join("app"));
    standard_plugins::install(&mut core, home);
    const SESSION: &str = "00000000-0000-4000-8000-000000000001";
    let channel = home.join("claude");
    fs::create_dir_all(channel.join("sessions")).unwrap();
    let now = SystemTime::now();
    fs::write(
        channel.join(format!("sessions/{SESSION}.json")),
        json!({"at":now.duration_since(UNIX_EPOCH).unwrap().as_millis()}).to_string(),
    )
    .unwrap();
    let provider = Provider::Claude;
    let clients = LocalClients::new(
        LocalClientPaths {
            claude_channel: channel.clone(),
            codex_data: home.join("codex"),
            receipts: home.join("receipts"),
        },
        vec![SessionTarget {
            provider,
            session_id: SESSION.into(),
            thread_id: None,
            parent_id: None,
        }],
    )
    .unwrap();
    for id in ["first", "second"] {
        let request = SendRequest {
            provider,
            session_id: SESSION.into(),
            request_id: id.into(),
            text: "secret".into(),
            form: PromptForm::Labelled,
            operation: Operation::Automatic,
            expected_turn_id: None,
            model: None,
            images: vec![],
            permission: None,
            reasoning_effort: None,
        };
        let send = || {
            clients
                .send_linked(
                    request.clone(),
                    Asked {
                        by: By::Agent,
                        agent: None,
                    },
                    now,
                    Some("m-1"),
                )
                .unwrap()
        };
        assert_eq!(send().state, DeliveryState::Waiting);
        send();
        let file = channel.join(format!("prompts/{SESSION}/{id}.json"));
        let refresh = || {
            clients
                .receipt(provider, SESSION, id)
                .unwrap()
                .unwrap()
                .state
        };
        if id == "first" {
            clients.cancel(provider, SESSION, id).unwrap();
            fs::write(&file, r#"{"cancelledAt":2}"#).unwrap();
            assert_eq!(refresh(), DeliveryState::Cancelled);
        } else {
            fs::write(&file, r#"{"takenAt":1}"#).unwrap();
            assert_eq!(refresh(), DeliveryState::Taken);
            fs::write(&file, r#"{"takenAt":1,"startedAt":2}"#).unwrap();
            assert_eq!(refresh(), DeliveryState::Started);
        }
        refresh();
        send();
    }
    #[cfg(feature = "fixtures")]
    {
        let fixture = fixtures::StartFixture::new();
        let starts = fixture.starts();
        for _ in 0..2 {
            let r = starts
                .start_linked(
                    fixture.request(),
                    &starts.offers_by(&fixture.sessions(), By::Here),
                    By::Here,
                    Some("m-2"),
                )
                .unwrap();
            assert_eq!(r.state, "started", "{r:?}");
        }
    }
    drop(core);
    let count = if cfg!(feature = "fixtures") { 6 } else { 4 };
    let mut lines = String::new();
    for _ in 0..200 {
        lines = fs::read_to_string(plugin.join("events.jsonl")).unwrap_or_default();
        if lines.lines().count() >= count {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let events: Vec<Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events.len(), count, "{lines}");
    for (i, pair) in events.as_chunks::<2>().0.iter().enumerate() {
        assert_eq!(pair[0]["type"], "session.message.sending");
        assert!(pair[0].get("text").is_none() && pair[0].get("channel").is_none());
        assert_eq!(
            pair[1]["type"],
            if i == 0 {
                "session.message.failed"
            } else {
                "session.message.delivered"
            }
        );
        assert_eq!(pair[1]["channel"], if i == 2 { "run" } else { "plugin" });
        for event in pair {
            assert_eq!(event["message_id"], if i == 2 { "m-2" } else { "m-1" });
            if i < 2 {
                assert_eq!(event["request_id"], ["first", "second"][i]);
            }
        }
        assert_eq!(pair[0]["request_id"], pair[1]["request_id"]);
    }
    assert_eq!(events[1]["code"], undelivered::CANCELLED);
}
