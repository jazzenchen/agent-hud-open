//! A command line and a desktop app of one agent are switched apart
//! (`agents::split`): turning one off hides only its sessions, and the
//! agent's data is read while either is on.
use super::*;

fn client<'a>(snapshot: &'a Value, id: &str) -> &'a Value {
    snapshot["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap()
}

fn session_ids(snapshot: &Value) -> Vec<String> {
    let mut ids = snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    ids.sort();
    ids
}

#[test]
fn a_key_used_by_another_agent_finds_the_provider_but_not_its_session_client() {
    let temp = tempfile::tempdir().unwrap();
    let mut backend = fixture(temp.path());
    for (evidence, present) in [
        (vec!["codex-provider-route"], false),
        (vec!["claude-provider-route", "pi-provider-route"], false),
        (vec!["configuration-file", "codex-provider-route"], true),
    ] {
        backend.set_provider_discovery(vec![ProviderDiscovery {
            id: "deepseek".into(),
            configured: true,
            evidence: evidence.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }]);
        let snapshot = backend.request("snapshot", json!({})).unwrap();
        let api = snapshot["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "deepseek")
            .unwrap();
        assert_eq!(api["detected"], true);
        assert_eq!(
            client(&snapshot, "deepseek")["detected"],
            present,
            "{evidence:?}"
        );
    }
}

#[test]
fn a_desktop_app_is_switched_apart_from_its_command_line() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".claude/projects/test");
    fs::create_dir_all(&root).unwrap();
    for (id, entrypoint) in [("cli-1", "cli"), ("desk-1", "claude-desktop")] {
        let row = json!({"sessionId":id,"type":"assistant","entrypoint":entrypoint,"timestamp":Utc::now().to_rfc3339(),"message":{"id":format!("m-{id}"),"usage":{"input_tokens":10,"output_tokens":3}}});
        fs::write(root.join(format!("{id}.jsonl")), format!("{row}\n")).unwrap();
    }
    let mut backend = fixture(temp.path());
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    assert_eq!(session_ids(&snapshot), ["cli-1", "desk-1"]);
    let desktop = snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "desk-1")
        .unwrap();
    assert_eq!(desktop["clientId"], "claude-desktop");
    assert_eq!(client(&snapshot, "claude-desktop")["detected"], true);
    assert_eq!(client(&snapshot, "claude-desktop")["group"], "anthropic");

    let snapshot = backend
        .request(
            "set_provider",
            json!({"id":"claude-desktop","enabled":false}),
        )
        .unwrap();
    assert_eq!(session_ids(&snapshot), ["cli-1"]);
    assert_eq!(client(&snapshot, "claude-desktop")["enabled"], false);
    assert_eq!(client(&snapshot, "claude")["enabled"], true);
    let provider = snapshot["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "claude")
        .unwrap();
    assert_eq!(provider["enabled"], true);

    // Turning the command line off keeps the desktop app where it is: off.
    let snapshot = backend
        .request("set_provider", json!({"id":"claude","enabled":false}))
        .unwrap();
    assert!(session_ids(&snapshot).is_empty());
    let snapshot = backend
        .request(
            "set_provider",
            json!({"id":"claude-desktop","enabled":true}),
        )
        .unwrap();
    assert_eq!(session_ids(&snapshot), ["desk-1"]);

    // The switches outlive the app.
    let mut reopened = fixture(temp.path());
    let snapshot = reopened.request("snapshot", json!({})).unwrap();
    assert_eq!(session_ids(&snapshot), ["desk-1"]);
    assert!(reopened
        .request(
            "set_provider",
            json!({"id":"claude-mobile","enabled":false})
        )
        .is_err());
}

/// A switch saved before the split, for the agent, holds for every client
/// split off it until that client is set itself.
#[test]
fn a_client_split_off_starts_from_its_agents_switch() {
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().join("app");
    fs::create_dir_all(&app).unwrap();
    fs::write(
        app.join("settings.json"),
        json!({"settings":{},"providers":{"codex":false}}).to_string(),
    )
    .unwrap();
    let mut backend = fixture(temp.path());
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    assert_eq!(client(&snapshot, "codex-desktop")["enabled"], false);
    let snapshot = backend
        .request("set_provider", json!({"id":"codex","enabled":true}))
        .unwrap();
    assert_eq!(client(&snapshot, "codex")["enabled"], true);
    assert_eq!(client(&snapshot, "codex-desktop")["enabled"], false);
}

/// Settings lists one row for each agent now, and the switches stay saved
/// under each client's id: what was on before is on, what was off is off,
/// the agent's data is read while any client is on, and the row's own
/// switch, which writes each client in turn, leaves none behind.
#[test]
fn switches_saved_for_each_client_hold_under_one_row_for_the_agent() {
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().join("app");
    fs::create_dir_all(&app).unwrap();
    let saved = json!({
        "claude": false, "claude-desktop": true,
        "codex": false, "codex-desktop": false,
        "antigravity": true, "antigravity-ide": false,
    });
    fs::write(
        app.join("settings.json"),
        json!({"settings":{},"providers":saved}).to_string(),
    )
    .unwrap();
    let mut backend = fixture(temp.path());
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    for (id, on) in saved.as_object().unwrap() {
        assert_eq!(&client(&snapshot, id)["enabled"], on, "{id}");
    }
    let agent = |snapshot: &Value, id: &str| {
        let providers = snapshot["providers"].as_array().unwrap().iter();
        providers.clone().find(|row| row["id"] == id).unwrap()["enabled"].clone()
    };
    assert_eq!(agent(&snapshot, "claude"), true);
    assert_eq!(agent(&snapshot, "codex"), false);
    assert_eq!(agent(&snapshot, "antigravity"), true);
    // A client never set keeps the agent's own switch.
    assert_eq!(client(&snapshot, "antigravity-cli")["enabled"], true);
    // The row's switch: every client of the agent, one after another.
    let mut snapshot = snapshot;
    for id in ["claude", "claude-desktop"] {
        snapshot = backend
            .request("set_provider", json!({"id":id,"enabled":false}))
            .unwrap();
    }
    assert_eq!(agent(&snapshot, "claude"), false);
    for id in ["codex", "codex-desktop"] {
        snapshot = backend
            .request("set_provider", json!({"id":id,"enabled":true}))
            .unwrap();
    }
    assert_eq!(client(&snapshot, "codex")["enabled"], true);
    assert_eq!(client(&snapshot, "codex-desktop")["enabled"], true);
    assert_eq!(agent(&snapshot, "codex"), true);
    // And it is what the next launch reads.
    let reopened = fixture(temp.path()).request("snapshot", json!({})).unwrap();
    assert_eq!(client(&reopened, "claude-desktop")["enabled"], false);
    assert_eq!(client(&reopened, "codex-desktop")["enabled"], true);
    assert_eq!(client(&reopened, "antigravity-ide")["enabled"], false);
}

/// Answering in the HUD is always on: a saved or newly set "off", for
/// every client or for one, hides no request.
#[test]
fn answering_in_the_hud_cannot_be_turned_off() {
    let temp = tempfile::tempdir().unwrap();
    let mut backend = fixture(temp.path());
    let requests = backend.requests();
    let at = Utc::now().timestamp_millis();
    let mut tickets = Vec::new();
    for (id, hud_only) in [("hook", false), ("acp", true)] {
        let view = json!({"source":"kimi","kind":"permission","sessionId":"kimi:s:main","hudOnly":hud_only});
        tickets.push(requests.register_native(id.into(), view, at).unwrap());
    }
    let shown = |snapshot: &Value| {
        let approvals = snapshot["approvals"].as_array().unwrap().iter();
        approvals.map(|card| card["id"].clone()).collect::<Vec<_>>()
    };
    let snapshot = backend.request("snapshot", json!({})).unwrap();
    assert_eq!(shown(&snapshot), ["hook", "acp"]);
    for (key, off) in [
        ("answerInHud", json!(false)),
        ("answerOff", json!(["kimi", "kimi-desktop"])),
    ] {
        let snapshot = backend
            .request("set_setting", json!({"key":key,"value":off}))
            .unwrap();
        assert_eq!(snapshot["settings"]["answerInHud"], true);
        assert_eq!(snapshot["settings"]["answerOff"], json!([]));
        let snapshot = backend.request("snapshot", json!({})).unwrap();
        assert_eq!(shown(&snapshot), ["hook", "acp"], "{key}");
    }
}

#[test]
fn quota_only_switches_hide_readings_independently_and_survive_restart() {
    let temp = tempfile::tempdir().unwrap();
    let mut core = fixture(temp.path());
    let readings = || AccountProjection {
        quotas: vec![json!({"vendor":"glm","usedPercent":25})],
        billing: vec![json!({"vendor":"minimax","amount":12,"currency":"CNY"})],
        ..Default::default()
    };
    core.set_account_projection(readings());
    let set = |core: &mut AgentHudCore, id: &str, enabled: bool| {
        core.request("set_provider", json!({"id":id,"enabled":enabled}))
            .unwrap()
    };
    let off = set(&mut core, "glm", false);
    let plans: Vec<_> = off["providers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["quotaOnly"] == true)
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert!(plans.contains(&"glm") && plans.contains(&"minimax"));
    assert!(!plans.contains(&"zcode"));
    assert_eq!(off["quotas"], json!([]));
    assert_eq!(off["billing"][0]["vendor"], "minimax");
    assert!(core.agent_on("zcode"));
    let off = set(&mut core, "minimax", false);
    assert_eq!(off["billing"], json!([]));
    assert!(core.agent_on("minimax-code"));
    drop(core);
    let mut reopened = fixture(temp.path());
    reopened.set_account_projection(readings());
    assert!(!reopened.agent_on("glm"));
    assert!(!reopened.agent_on("minimax"));
    assert_eq!(
        set(&mut reopened, "glm", true)["quotas"][0]["vendor"],
        "glm"
    );
    assert_eq!(
        set(&mut reopened, "minimax", true)["billing"][0]["vendor"],
        "minimax"
    );
}
