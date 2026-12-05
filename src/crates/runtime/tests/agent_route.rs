//! The person's route from Settings to every check. One test, in a process
//! of its own: what is on is the whole process's. Client hooks stay off and
//! no account is read here, so nothing looks for a real language server or
//! runs a real `agy`.
use agent_hud_platform::delivery::{route, Access, By, Use};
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
fn only_settings_turns_a_route_on_and_every_check_follows_it() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("app-data");
    let mut runtime = Runtime::with_sources(Vec::new(), data.clone()).unwrap();
    let notice = |runtime: &mut Runtime, route: &str| {
        let asked = json!({"agent": "antigravity", "route": route});
        runtime.request("agent_route_notice", asked).unwrap()
    };
    let agy = notice(&mut runtime, "agy");
    assert!(!agy["parts"].as_array().unwrap().is_empty());
    // Whether agy is installed, looked for (never run) at each ask; this
    // computer's answer is its own, so only its shape is checked.
    assert_eq!(agy["program"]["name"], "agy");
    assert!(agy["program"]["found"].is_boolean());
    let program = json!({"agent": "antigravity", "route": "agy"});
    let program = runtime.request("agent_route_program", program).unwrap();
    assert_eq!(program["name"], "agy");
    assert!(program["install"].as_str().unwrap().starts_with("https://"));
    // That answer goes to every transport and never says where. Settings on
    // this computer gets the install record's line: where agy was found, or
    // every place looked at.
    assert!(program.get("path").is_none() && program.get("looked").is_none());
    let asked = json!({"agent": "antigravity", "route": "agy"});
    let detail = || agent_hud_runtime::agent_route_program_detail(&asked).unwrap();
    assert_eq!(detail()["client"], "antigravity-cli");
    assert_eq!(detail()["found"], program["found"]);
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
    assert!(notice(&mut runtime, "languageServer")["program"].is_null());
    assert!(runtime
        .request("agent_route_notice", json!({"agent": "claude"}))
        .is_err());
    assert!(!open(Use::Starts) && !open(Use::Messages));

    // None of the general ways in, which are all a tool, the engine, a
    // phone or a web page has.
    let on = json!({"agent": "antigravity", "route": "agy", "notice": agy["version"]});
    let saved = json!({"antigravity": {"route": "agy", "notice": agy["version"]}});
    assert!(runtime.request("set_agent_route", on.clone()).is_err());
    assert!(runtime.local_query("set_agent_route", on.clone()).is_err());
    assert!(runtime.set_presentation("agentRoutes", &saved).is_err());
    let setting = json!({"key": "agentRoutes", "value": saved});
    assert!(runtime.request("set_setting", setting).is_err());
    // Nor Settings itself, for a notice that is not the current one.
    let mut unread = on.clone();
    unread["notice"] = json!(agy["version"].as_u64().unwrap() + 1);
    assert!(runtime.set_agent_route(&unread).is_err());
    assert!(antigravity_off() && !open(Use::Starts));

    let snapshot = runtime.set_agent_route(&on).unwrap();
    // Kimi Code's KAP route is on too, with nothing saved for it.
    let kap = |r: &&route::Route| (r.agent, r.id) == ("kimi", "kap");
    assert!(route::all_on().iter().any(kap));
    assert!(open(Use::Starts) && open(Use::Models) && open(Use::QuotaCommand));
    // Messages and permission requests too, for the sessions `agy acp`
    // started; the language server stays closed.
    assert!(!open(Use::LocalService) && open(Use::Messages) && open(Use::Requests));
    let (can, closed) = features(&snapshot);
    assert_eq!(can, json!(["live", "answer", "talk", "tools"]));
    assert_eq!(closed, json!({}));

    let version = notice(&mut runtime, "languageServer")["version"].clone();
    let server = json!({"agent": "antigravity", "route": "languageServer", "notice": version});
    let snapshot = runtime.set_agent_route(&server).unwrap();
    assert!(open(Use::LocalService) && open(Use::Messages) && open(Use::Requests));
    assert!(!open(Use::CommandLine) && !open(Use::QuotaCommand));
    assert!(!open(Use::SavedSignIn) && !open(Use::DebugPort));
    let (can, closed) = features(&snapshot);
    assert_eq!(can, json!(["live", "answer", "talk", "tools"]));
    assert_eq!(closed, json!({}));

    // Another copy of the app turned it off: the next snapshot follows.
    let file = data.join("settings.json");
    let mut settings: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(
        settings["settings"]["agentRoutes"]["antigravity"]["route"],
        "languageServer"
    );
    settings["settings"]["agentRoutes"] = json!({});
    std::fs::write(&file, settings.to_string()).unwrap();
    runtime.request("request_snapshot", json!({})).unwrap();
    assert!(!open(Use::LocalService) && !open(Use::Starts));
    let snapshot = runtime.request("request_snapshot", json!({})).unwrap();
    let (can, closed) = features(&snapshot);
    assert_eq!(can, json!(["live", "tools"]));
    assert!(closed["talk"].as_str().unwrap().starts_with("Off."));

    // Off is always taken, with no notice.
    runtime.set_agent_route(&on).unwrap();
    runtime
        .set_agent_route(&json!({"agent": "antigravity", "route": null}))
        .unwrap();
    assert!(antigravity_off() && !open(Use::Starts));
}

/// No route of Antigravity's is on; Kimi Code's is on by default and stays.
fn antigravity_off() -> bool {
    route::all_on()
        .iter()
        .all(|route| route.agent != "antigravity")
}
