#![cfg(unix)]
use agent_hud_core::AgentHudCore;
use agent_hud_platform::standard_plugins;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

#[test]
fn settings_require_explicit_grants_filter_live_events_and_revoke_without_restart() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let base = home.join(".agent-hud");
    let folder = base.join("plugins/ask");
    fs::create_dir_all(&folder).unwrap();
    let manifest = folder.join("plugin.json");
    let config = base.join("enabled-plugins.json");
    fs::write(&config, r#"{"other":[]}"#).unwrap();
    let script = folder.join("record");
    fs::write(&script, "#!/bin/sh\n/bin/cat >> events\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(&manifest,json!({"name":"ask","permissions":["content"],"hooks":{"session.request.*":[{"type":"command","command":"./record"}]}}).to_string()).unwrap();
    let mut core = AgentHudCore::new(vec![], home.join("app"));
    let mut plugins = standard_plugins::install(&mut core, home);
    let rows = plugins.settings(&mut core, home, &json!({})).unwrap();
    assert_eq!(rows[0]["enabled"], false);
    assert_eq!(rows[0]["requiresContent"], true);
    assert_eq!(rows[1]["valid"], false);
    let mut change = json!({"name":"ask","revision":rows[0]["revision"],"enabled":true,"events":["session.request.opened"]});
    for bad in [
        change.clone(),
        json!({"content":true,"events":["quota.low"],"enabled":true,"name":"ask","revision":rows[0]["revision"]}),
    ] {
        assert!(plugins
            .settings(&mut core, home, &json!({"change":bad}))
            .is_err());
    }
    change["content"] = json!(true);
    let rows = plugins
        .settings(&mut core, home, &json!({"change":change}))
        .unwrap();
    assert_eq!(rows[0]["enabled"], true);
    assert_eq!(rows[0]["selected"], change["events"]);
    let requests = core.requests();
    let ask = |id: &str| {
        let _ticket = requests
            .register_native(
                id.into(),
                json!({"source":"claude","sessionId":"s","detail":"private"}),
                1,
            )
            .unwrap();
        requests.cancel(id);
    };
    ask("a");
    ask("b");
    let read = || fs::read_to_string(folder.join("events")).unwrap_or_default();
    for _ in 0..200 {
        if read().contains("\"request_id\":\"b\"") {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let lines = read();
    assert_eq!(lines.lines().count(), 2, "{lines}");
    assert!(lines.contains("private"));
    assert!(!lines.contains("closed"));
    // Changing a valid manifest between review and save requires a new review.
    let original = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, original.replace("./record", "record")).unwrap();
    assert!(plugins
        .settings(&mut core, home, &json!({"change":change}))
        .is_err());
    fs::write(&manifest, "{}").unwrap();
    assert!(plugins
        .settings(&mut core, home, &json!({"change":change}))
        .is_err());
    let rows = plugins
        .settings(
            &mut core,
            home,
            &json!({"change":{"name":"ask","enabled":false}}),
        )
        .unwrap();
    assert_eq!(
        rows.as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == "ask")
            .unwrap()["enabled"],
        false
    );
    ask("c");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&config).unwrap()).unwrap(),
        json!({"other":[]})
    );
    assert_eq!(read(), lines);
    fs::write(&manifest, original).unwrap();
    plugins
        .settings(&mut core, home, &json!({"change":change}))
        .unwrap();
    ask("d");
    for _ in 0..200 {
        if read().contains("\"request_id\":\"d\"") {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(read().lines().count(), 3);
    assert!(!read().contains("\"request_id\":\"c\""));
    let mut restarted = AgentHudCore::new(vec![], home.join("next"));
    let mut loaded = standard_plugins::install(&mut restarted, home);
    let rows = loaded.settings(&mut restarted, home, &json!({})).unwrap();
    assert_eq!(rows[0]["selected"], change["events"]);
    fs::write(&config, "broken").unwrap();
    assert!(plugins
        .settings(
            &mut core,
            home,
            &json!({"change":{"name":"other","enabled":false}})
        )
        .is_err());
    assert_eq!(fs::read_to_string(&config).unwrap(), "broken");
}
