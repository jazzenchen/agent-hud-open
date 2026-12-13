//! Archiving in each agent and restoring there, through one interface.
use super::super::{fixtures::StartFixture, kap::KapDriver};
use super::*;
use crate::claude_plugin::write_json;
use crate::kap::stand_in::{self, StandIn};
use agent_hud_agents::access::Access;
use agent_hud_agents::kimi::kap::KAP;
use serde_json::{json, Value};
use std::fs;

const ON: Access = Access::with_route(Some(&KAP));

fn clients(fixture: &StartFixture) -> LocalClients {
    let paths = LocalClientPaths {
        claude_channel: fixture.root.join("claude-channel"),
        codex_data: fixture.home().join(".codex"),
        receipts: fixture.receipts(),
    };
    LocalClients::new(paths, Vec::new()).unwrap()
}

/// The drivers over `clients`, with the starts of the fixture.
fn drivers(fixture: &StartFixture, clients: &LocalClients) -> SessionDrivers {
    SessionDrivers::new(clients, &fixture.starts())
}

fn sessions<const N: usize>(ids: [&str; N]) -> [SessionRef; N] {
    ids.map(SessionRef::new)
}

/// What stands in the way of archiving in each client, as the windows word
/// it; a client that is not here is asked.
#[test]
fn a_client_that_is_not_told_says_why_in_a_code_of_its_own() {
    let fixture = StartFixture::new();
    let drivers = drivers(&fixture, &clients(&fixture));
    let cannot = |agent: &str, client: &str| json!(drivers.along(agent, client).cannot());
    for (agent, client, why) in [
        ("claude", "claude", "noArchive"),
        ("codebuddy", "codebuddy", "noArchive"),
        ("copilot", "copilot", "noArchive"),
        ("pi", "pi", "noArchive"),
        ("cursor", "cursor", "appOnly"),
        ("workbuddy", "workbuddy", "appOnly"),
        ("zcode", "zcode", "appOnly"),
        ("droid", "droid", "needsKey"),
        ("hermes", "hermes", "needsKey"),
        ("antigravity", "antigravity-cli", "notYet"),
        ("antigravity", "antigravity-ide", "notYet"),
        ("goose", "goose", "notYet"),
        ("opencode", "opencode", "notYet"),
        ("openclaw", "openclaw", "notYet"),
        // No Codex was given, nor a driver for Harness and Kimi.
        ("codex", "codex", "notInstalled"),
        ("deepseek", "deepseek", "notYet"),
        ("kimi", "kimi", "notYet"),
    ] {
        assert_eq!(cannot(agent, client), json!(why), "{client}");
        let along = drivers.along(agent, client);
        assert_eq!(json!(along), json!("no"), "{client}");
        assert_eq!(drivers.way_in(agent, along), None, "{client}");
        let one = [SessionRef {
            client: Some(client.into()),
            ..SessionRef::new("a")
        }];
        assert_eq!(drivers.along_session(agent, &one[0]), along, "{client}");
        assert_eq!(drivers.archive(agent, &one), [Came::Unsupported]);
        assert_eq!(drivers.restore(agent, &one), [Came::Unsupported]);
    }
    let app = drivers.along("claude", "claude-desktop");
    assert_eq!(app, Along::NeedsPlugin);
}

#[test]
fn kimi_is_told_over_kap_and_waits_while_it_does_not_run() {
    let fixture = StartFixture::new();
    let home = fixture.root.join("kimi-code");
    let at = |access| {
        let clients = clients(&fixture).with_kap(Some(KapDriver::at(&home, access)));
        drivers(&fixture, &clients)
    };
    let off = at(Access::with_route(None));
    assert_eq!(
        off.along("kimi", "kimi"),
        Along::No(Cannot::TurnedOff),
        "its route is off"
    );
    let one = [SessionRef::new("kimi:session_1:main")];
    let came = off.archive("kimi", &one);
    assert_eq!(came, [Came::Unsupported], "and is waited for by nobody");
    let drivers = at(ON);
    let sessions = sessions(["kimi:session_1:main", "kimi:session_2:main"]);
    assert_eq!(drivers.along("kimi", "kimi"), Along::WhenRunning);
    assert_eq!(
        drivers.archive("kimi", &sessions),
        [Came::NOT_RUNNING, Came::NOT_RUNNING]
    );
    for (agent, person) in [("antigravity", true), ("qwen", true), ("kimi", false)] {
        assert_eq!(drivers.asks_for_a_person(agent), person, "{agent}");
    }
    let server = StandIn::start(&home, "kimi-code-desktop", |request| {
        if request.path.contains("session_2") {
            return stand_in::refused(40401, "session session_2 does not exist");
        }
        stand_in::desktop(request)
    });
    assert_eq!(
        drivers.archive("kimi", &sessions),
        [Came::Done, Came::REFUSED]
    );
    assert_eq!(drivers.restore("kimi", &sessions[..1]), [Came::Done]);
    let paths = server
        .requests()
        .into_iter()
        .map(|request| (request.path, request.body))
        .collect::<Vec<_>>();
    let sent = |path: &str| paths.contains(&(format!("/api/v1/sessions/{path}"), json!({})));
    assert!(sent("session_1:archive") && sent("session_1:restore"));
}

/// A Harness host checks in with a plugin of `version`.
fn checks_in(channel: &std::path::Path, version: u64) {
    let host = json!({"desktop":true,"channelVersion":version});
    write_json(&channel.join("hosts/77.json"), &host).unwrap();
}

/// A Harness host that answers each request it is left as `answer` says.
fn harness(channel: std::path::PathBuf, answer: fn(&Value) -> Value) {
    checks_in(&channel, 7);
    std::thread::spawn(move || {
        let folder = channel.join("archives/77");
        for _ in 0..1_000 {
            for file in fs::read_dir(&folder).into_iter().flatten().flatten() {
                // Not one still being written beside its name, as the plugin.
                if file.path().extension().is_none_or(|kind| kind != "json") {
                    continue;
                }
                let Ok(data) = fs::read(file.path()) else {
                    continue;
                };
                let Ok(request) = serde_json::from_slice::<Value>(&data) else {
                    continue;
                };
                if request.get("sessionId").is_some() {
                    let _ = write_json(&file.path(), &answer(&request));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    });
}

#[test]
fn harness_is_told_through_the_plugin_in_a_running_host() {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    crate::os::private_directory(&channel).unwrap();
    crate::os::private_directory(&channel.join("hosts")).unwrap();
    let clients = clients(&fixture).with_deepseek_channel(Some(channel.clone()));
    let drivers = drivers(&fixture, &clients);
    let along = || drivers.along("deepseek", "deepseek");
    assert_eq!(along(), Along::WhenRunning);
    let sessions = sessions([
        "deepseek:session-a",
        "deepseek:session-busy",
        "deepseek:session-gone",
    ]);
    let tell = || drivers.archive("deepseek", &sessions);
    assert_eq!(tell(), [const { Came::NOT_RUNNING }; 3], "no host runs");
    checks_in(&channel, 6);
    assert_eq!(
        tell(),
        [const { Came::NOT_RUNNING }; 3],
        "its plugin cannot yet"
    );
    assert_eq!(along(), Along::WhenRunning);
    harness(channel.clone(), |request| {
        assert_eq!(request["archived"], true);
        match request["sessionId"].as_str().unwrap() {
            "session-a" => json!({"takenAt":1,"doneAt":2}),
            "session-busy" => json!({"takenAt":1,"refused":"active","active":true}),
            _ => json!({"takenAt":1,"refused":"unknown"}),
        }
    });
    assert_eq!(along(), Along::Yes);
    assert_eq!(tell(), [Came::Done, Came::IN_USE, Came::REFUSED]);
    let left = fs::read_dir(channel.join("archives/77"));
    assert_eq!(left.map_or(0, Iterator::count), 0, "no request is left");
}
