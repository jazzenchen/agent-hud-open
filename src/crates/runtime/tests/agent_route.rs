//! The person's switch from Settings to every check. One test, in a process
//! of its own: what is on is the whole process's. Client hooks stay off and
//! no account is read here, so nothing looks for a real language server or
//! runs a real `agy`.
use agent_hud_platform::delivery::{Access, By, Use};
use agent_hud_runtime::Runtime;
use serde_json::{json, Value};

fn open(what: Use) -> bool {
    Access::BUILT_IN
        .closed("antigravity", what, By::Here)
        .is_none()
}

fn features(snapshot: &Value) -> (Value, Value) {
    let clients = snapshot["clients"].as_array().unwrap();
    let row = clients.iter().find(|row| row["id"] == "antigravity-cli");
    let row = row.unwrap();
    (row["features"].clone(), row["closedFeatures"].clone())
}

#[test]
fn only_settings_turns_a_switch_on_and_every_check_follows_it() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("app-data");
    let mut runtime = Runtime::with_sources(Vec::new(), data.clone()).unwrap();
    // Only the desktop host starts a daemon. Check the setting and the
    // persisted opt-out without launching Codex or touching the login environment.
    let sharing = &agent_hud_platform::delivery::CODEX_SHARING;
    let enabled = || agent_hud_platform::brand::switched_on(sharing);
    let brands = agent_hud_runtime::brand_rows(&json!({})).unwrap();
    let option = brands
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "codex")
        .and_then(|row| row["switches"].as_array())
        .and_then(|options| options.iter().find(|entry| entry["id"] == sharing.id));
    assert_eq!(enabled(), option.is_some());
    if let Some(option) = option {
        assert_eq!(option["on"], true);
    }
    let off = json!({"id": sharing.id, "on": false});
    assert!(runtime
        .local_query("set_agent_switch", off.clone())
        .is_err());
    let snapshot = runtime.set_agent_switch(&off).unwrap();
    assert_eq!(snapshot["settings"]["agentSwitches"][sharing.id], false);
    assert!(!enabled());
    drop(runtime);
    let mut runtime = Runtime::with_sources(Vec::new(), data.clone()).unwrap();
    assert!(!enabled());
    // Where agy is names the person's folders: no request says it, and
    // Settings on this computer gets the install record's line, with where
    // it was found or every place looked at.
    let asked = json!({"agent": "antigravity", "route": "agy"});
    assert!(runtime
        .request("agent_route_program", asked.clone())
        .is_err());
    assert!(runtime.request("agent_route_notice", asked).is_err());
    let detail = || {
        let record = agent_hud_runtime::client_installs(&json!({})).unwrap();
        let mut lines = record.as_array().unwrap().iter();
        let agy = |line: &&Value| line["client"] == "antigravity-cli" && line["surface"] == "cli";
        lines.find(agy).unwrap().clone()
    };
    if detail()["found"] == true {
        assert!(detail()["path"].is_string() && detail()["source"].is_string());
    } else {
        assert!(!detail()["looked"].as_array().unwrap().is_empty());
    }
    // A program path is written through Settings' own action alone. It is
    // saved whatever a check says, and the check's answer is a reminder.
    let nowhere = home.path().join("no-such-agy");
    let nowhere = nowhere.to_string_lossy().into_owned();
    let written = json!({"client": "antigravity-cli", "path": nowhere});
    assert!(runtime
        .request("set_program_path", written.clone())
        .is_err());
    let setting = json!({"key": "programPaths", "value": {"antigravity-cli": nowhere}});
    assert!(runtime.request("set_setting", setting).is_err());
    assert!(detail()["written"].is_null() && detail()["problemKind"].is_null());
    let snapshot = runtime.set_program_path(&written).unwrap();
    assert_eq!(
        snapshot["settings"]["programPaths"]["antigravity-cli"],
        nowhere
    );
    assert_eq!(detail()["written"], nowhere);
    assert_eq!(detail()["problemKind"], "missing");
    assert_eq!(detail()["looked"][0], nowhere);
    // The set path is the only one used: nothing is there, so nothing is
    // found, whatever is installed elsewhere.
    assert_eq!(detail()["found"], false);
    let forgotten = json!({"client": "antigravity-cli", "path": null});
    runtime.set_program_path(&forgotten).unwrap();
    assert!(detail()["written"].is_null() && detail()["problemKind"].is_null());
    // Antigravity's command line is on from the start, with no notice to
    // agree to; its language server waits for its switch.
    const SERVICE: &str = "antigravity.languageServer";
    assert!(open(Use::Starts) && open(Use::Messages) && open(Use::Requests));
    assert!(open(Use::Models) && open(Use::QuotaCommand) && open(Use::CommandLine));
    assert!(!open(Use::LocalService));
    assert!(!open(Use::SavedSignIn) && !open(Use::DebugPort));

    // None of the general ways in, which are all a tool, the engine, a
    // phone or a web page has, turns the switch on.
    let on = json!({"id": SERVICE, "on": true});
    assert!(runtime.request("set_agent_switch", on.clone()).is_err());
    assert!(runtime.local_query("set_agent_switch", on.clone()).is_err());
    let saved = json!({ SERVICE: true });
    assert!(runtime.set_presentation("agentSwitches", &saved).is_err());
    let setting = json!({"key": "agentSwitches", "value": saved});
    assert!(runtime.request("set_setting", setting).is_err());
    assert!(!open(Use::LocalService));
    // Settings' own action does, at once.
    let snapshot = runtime.set_agent_switch(&on).unwrap();
    assert_eq!(snapshot["settings"]["agentSwitches"][SERVICE], true);
    assert!(open(Use::LocalService) && open(Use::Messages) && open(Use::Starts));
    assert!(!open(Use::SavedSignIn) && !open(Use::DebugPort));
    let (can, closed) = features(&snapshot);
    assert_eq!(can, json!(["live", "answer", "talk", "tools"]));
    assert_eq!(closed, json!({}));

    // Another copy of the app turned it off: the next snapshot follows.
    let file = data.join("settings.json");
    let mut settings: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(settings["settings"]["agentSwitches"][SERVICE], true);
    settings["settings"]["agentSwitches"] = json!({ SERVICE: false });
    std::fs::write(&file, settings.to_string()).unwrap();
    runtime.request("request_snapshot", json!({})).unwrap();
    assert!(!open(Use::LocalService) && open(Use::Starts));

    // Off is taken the same way.
    runtime.set_agent_switch(&on).unwrap();
    assert!(open(Use::LocalService));
    runtime
        .set_agent_switch(&json!({"id": SERVICE, "on": false}))
        .unwrap();
    assert!(!open(Use::LocalService) && open(Use::Starts));
}
