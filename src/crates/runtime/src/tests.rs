use super::*;
use std::{collections::HashMap, fs, path::Path};

#[cfg(unix)]
#[path = "antigravity_cli_tests_unix.rs"]
mod antigravity_cli;
#[cfg(windows)]
#[path = "antigravity_cli_tests_windows.rs"]
mod antigravity_cli;

fn isolated(root: &Path) -> Runtime {
    fs::create_dir_all(root.join("home")).unwrap();
    Runtime::with_sources(Vec::new(), root.join("app-data")).unwrap()
}

fn delegate(runtime: &Runtime, root: &Path) {
    // A regular fixture file satisfies the fixed-owner identity check. It is
    // deliberately never launched; this tests installation and persistence.
    let executable = root.join("fixed hook owner");
    fs::write(&executable, b"fixture only; never execute").unwrap();
    runtime
        .hooks_handle()
        .lock()
        .unwrap()
        .delegate_owner(hooks::InstallContext {
            home: root.join("home"),
            environment: HashMap::new(),
            canonical_executable: Some(executable.clone()),
            executable,
        })
        .unwrap();
}

fn status(runtime: &mut Runtime) -> Value {
    runtime
        .request("antigravity_cli_status", json!({}))
        .unwrap()
}

fn set_paths(runtime: &mut Runtime, value: Value) -> Result<Value, String> {
    runtime.request(
        "set_setting",
        json!({"key":"antigravityCliSettings","value":value}),
    )
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn antigravity_cli_rejects_invalid_lists_and_missing_owners_without_file_changes() {
    let temp = tempfile::tempdir().unwrap();
    let mut runtime = isolated(temp.path());
    let path = temp.path().join("home/profile/settings.json");
    assert_eq!(status(&mut runtime)["installable"], false);
    assert!(status(&mut runtime)["notice"]
        .as_str()
        .is_some_and(|text| !text.is_empty()));
    assert!(set_paths(&mut runtime, json!([path])).is_err());
    assert!(!path.exists());

    delegate(&runtime, temp.path());
    for invalid in [
        json!(null),
        json!("settings.json"),
        json!([1]),
        json!([""]),
        json!([" /path"]),
        json!(["/path\0invalid"]),
    ] {
        assert!(set_paths(&mut runtime, invalid).is_err());
        assert!(!path.exists());
        assert!(runtime.core.antigravity_cli_settings().is_empty());
        assert!(!temp.path().join("app-data/settings.json").exists());
    }
}

#[test]
fn a_click_opens_from_the_snapshot_only_a_session_it_lists() {
    let snapshot = json!({
        "sessions": [{"id": "s1", "navigationTarget": null}],
        "islandEvents": [
            {"sessionId": "e1", "navigationTarget": {"kind": "antigravity-conversation", "id": "ev"}}
        ]
    });
    // Unlisted, even with an event's target: the Runtime resolves it as before.
    for id in ["missing", "e1"] {
        assert_eq!(
            open_cached_session(&snapshot, id, false),
            CachedOpen::Unlisted
        );
        assert_eq!(
            open_cached_session(&json!({}), id, false),
            CachedOpen::Unlisted
        );
    }
    // No way back: straight to its log, with no client asked.
    assert_eq!(
        open_cached_session(&snapshot, "s1", false),
        CachedOpen::Reveal
    );
    assert_eq!(
        open_cached_session(&snapshot, "s1", true),
        CachedOpen::Done(Ok(json!({"opened": true, "action": "demo"})))
    );
}

#[test]
fn external_quota_save_waits_for_the_active_account_read() {
    use std::sync::mpsc::{channel, sync_channel, RecvTimeoutError};
    use std::time::Duration;
    let temp = tempfile::tempdir().unwrap();
    let mut runtime = isolated(temp.path());
    let settings = temp.path().join("app-data/settings.json");
    let gate = runtime.collection_gate();
    let reading = gate.lock();
    let (ready, started) = sync_channel(0);
    let (saved, result) = channel();
    let writer = std::thread::spawn(move || {
        let gate = runtime.collection_gate();
        let params = json!({"key":"quotaSource","value":{"claude":"external-file"}});
        ready.send(()).unwrap();
        let _turn = Runtime::collection_turn(&gate, "set_setting", &params);
        saved.send(runtime.request("set_setting", params)).unwrap();
    });
    started.recv().unwrap();
    assert!(matches!(
        result.recv_timeout(Duration::from_millis(100)),
        Err(RecvTimeoutError::Timeout)
    ));
    assert!(!settings.exists());
    drop(reading);
    let snapshot = result
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    writer.join().unwrap();
    assert_eq!(
        snapshot["settings"]["quotaSource"]["claude"],
        "external-file"
    );
    assert_eq!(read(&settings)["settings"]["quotaReading"]["claude"], "off");
}

#[test]
fn quota_edits_share_the_collection_gate_but_appearance_does_not() {
    let gate = CollectionGate::default();
    for key in ["quotaSource", "quotaReading"] {
        let params = json!({"key":key,"value":{}});
        let turn = Runtime::collection_turn(&gate, "set_setting", &params);
        assert!(
            gate.try_lock().is_none(),
            "{key} must exclude account reads"
        );
        drop(turn);
        assert!(gate.try_lock().is_some());
    }
    for method in ["snapshot", "refresh", "request_snapshot"] {
        assert!(Runtime::collection_turn(&gate, method, &Value::Null).is_some());
    }
    assert!(Runtime::collection_turn(
        &gate,
        "set_setting",
        &json!({"key":"appearance","value":"system"})
    )
    .is_none());
}

#[test]
fn external_quota_save_returns_the_new_choice_without_the_previous_accounts() {
    let temp = tempfile::tempdir().unwrap();
    let mut runtime = isolated(temp.path());
    let gate = runtime.collection_gate();
    let _turn = gate.lock();
    let service = AccountService::new(
        temp.path().join("home"),
        temp.path().join("app-data"),
        Default::default(),
        runtime.collection_gate(),
    )
    .unwrap();
    // Only exercise the projection and settings. Never run a provider.
    service.stop();
    runtime.accounts = Some(service);
    runtime.core.set_account_projection(AccountProjection {
        providers: [("claude".into(), json!({"status":"ready"}))].into(),
        accounts: vec![json!({"provider":"claude","id":"previous","label":"Previous account"})],
        quotas: vec![
            json!({"vendor":"claude","id":"previous:5h","accountId":"previous","usedPercent":87}),
        ],
        ..Default::default()
    });
    let before = runtime.request("request_snapshot", json!({})).unwrap();
    assert_eq!(before["quotas"][0]["accountId"], "previous");
    let params = json!({"key":"quotaSource","value":{"claude":"external-file"}});
    let saved = runtime.request("set_setting", params).unwrap();
    for snapshot in [
        saved,
        runtime.request("request_snapshot", json!({})).unwrap(),
    ] {
        assert_eq!(snapshot["accounts"], json!([]));
        assert_eq!(snapshot["quotas"], json!([]));
        let claude = snapshot["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "claude")
            .unwrap();
        assert_eq!(claude["quotaReading"]["level"], "off");
        assert_eq!(
            claude["accountStatus"]["quotaSources"]["choice"],
            "external-file"
        );
    }
}

#[test]
fn live_web_balance_disappears_in_the_request_that_revokes_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut runtime = isolated(dir.path());
    let id = "workbuddy-intl";
    let seed = |runtime: &mut Runtime| {
        runtime.core.set_account_projection(AccountProjection {
            billing: vec![json!({"id":"fixture","vendor":id,"amount":12.34,"currency":"credits"})],
            accounts: vec![json!({"id":"fixture","provider":id,"label":"Fixture"})],
            ..Default::default()
        });
        let view = runtime.request("request_snapshot", json!({})).unwrap();
        assert_eq!(view["billing"][0]["amount"], 12.34);
    };
    let empty = |view: Value| {
        assert_eq!(view["billing"], json!([]));
        assert_eq!(view["accounts"], json!([]));
    };
    seed(&mut runtime);
    // A different page can still hold an old copy of this provider's setting.
    let view = runtime
        .request(
            "set_setting",
            json!({"key":"quotaReading","provider":"workbuddy","value":{"workbuddy":"off",(id):"off"}}),
        )
        .unwrap();
    assert_eq!(view["billing"][0]["amount"], 12.34);
    for level in ["off", "full"] {
        empty(
            runtime
                .request(
                    "set_setting",
                    json!({"key":"quotaReading","provider":id,"value":{(id):level}}),
                )
                .unwrap(),
        );
    }
    seed(&mut runtime);
    for enabled in [false, true] {
        empty(
            runtime
                .request("set_provider", json!({"id":id, "enabled":enabled}))
                .unwrap(),
        );
    }
    // A real account service with no enabled readers and no saved sessions.
    runtime.accounts = Some(
        AccountService::new(
            dir.path().join("home"),
            dir.path().join("data"),
            Default::default(),
            runtime.collection_gate(),
        )
        .unwrap(),
    );
    seed(&mut runtime);
    runtime
        .request(
            "web_sign_out",
            json!({"provider":id,"host":"www.workbuddy.ai"}),
        )
        .unwrap();
    empty(runtime.request("request_snapshot", json!({})).unwrap());
    runtime.accounts.as_ref().unwrap().stop();
}
