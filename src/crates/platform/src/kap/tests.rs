use super::stand_in::{self, StandIn};
use super::*;
use serde_json::json;

const WAIT: Duration = Duration::from_secs(5);

fn kimi_home() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("kimi-code");
    (temp, home)
}

#[test]
fn nothing_registered_or_no_key_is_not_running() {
    let (_temp, home) = kimi_home();
    assert_eq!(Server::find(&home, WAIT).unwrap_err(), KapError::NotRunning);
    let server = StandIn::start(&home, "kimi-code-desktop", stand_in::desktop);
    std::fs::remove_file(home.join("server.token")).unwrap();
    assert_eq!(Server::find(&home, WAIT).unwrap_err(), KapError::NotRunning);
    assert!(server.requests().is_empty());
}

#[test]
fn a_registered_server_is_found_by_its_guide_and_the_desktop_app_first() {
    let (_temp, home) = kimi_home();
    let web = StandIn::start(&home, "kimi-code-cli", stand_in::desktop);
    let desktop = StandIn::start(&home, "kimi-code-desktop", stand_in::desktop);
    let found = Server::find(&home, WAIT).unwrap();
    assert_eq!(found.origin(), desktop.origin());
    // One that does not answer its guide speaks no KAP and is passed over.
    let (_temp, home) = kimi_home();
    let _old = StandIn::start(&home, "kimi-code-desktop", |_| (404, json!({})));
    let web_only = StandIn::start(&home, "kimi-code-cli", stand_in::desktop);
    assert_eq!(
        Server::find(&home, WAIT).unwrap().origin(),
        web_only.origin()
    );
    assert!(web.requests().is_empty());
    // The key never shows in what is printed of a server.
    assert!(!format!("{found:?}").contains(stand_in::TOKEN));
}

/// `kimi web --json` prints where it is once it is ready.
#[test]
fn a_started_server_is_reached_where_it_says_and_only_on_this_computer() {
    let ready = |origin: &str, token: &str| {
        let line = json!({"origin":origin,"ws_url":"ws://x","token":token,
            "kimi_agent_protocol_version":"1.0.0"});
        Server::started(&line.to_string(), WAIT)
    };
    let server = ready("http://127.0.0.1:54123", "k").unwrap();
    assert_eq!(server.origin(), "http://127.0.0.1:54123");
    assert!(!format!("{server:?}").contains("\"k\""));
    assert!(ready("http://192.168.1.2:54123", "k").is_none());
    assert!(ready("http://127.0.0.1:54123@kimi.example", "k").is_none());
    assert!(ready("http://127.0.0.1:54123", "").is_none());
    assert!(Server::started("Kimi Code is ready", WAIT).is_none());
}

#[test]
fn only_loopback_servers_whose_process_runs_are_registered() {
    let file = |host: &str, pid: u32| {
        json!({"pid": pid, "host": host, "port": 4000, "started_at": 2, "product": "x"}).to_string()
    };
    let own = std::process::id();
    assert_eq!(
        instance(&file("0.0.0.0", own)).unwrap().origin,
        "http://127.0.0.1:4000"
    );
    assert_eq!(
        instance(&file("::1", own)).unwrap().origin,
        "http://[::1]:4000"
    );
    assert!(instance(&file("192.168.1.2", own)).is_none());
    assert!(instance(&file("kimi.example", own)).is_none());
    assert!(instance(&json!({"pid": own, "host": "127.0.0.1", "port": 0}).to_string()).is_none());
    let (_temp, home) = kimi_home();
    let instances = home.join("server").join("instances");
    std::fs::create_dir_all(&instances).unwrap(); // plain directory
    std::fs::write(instances.join("a.json"), file("127.0.0.1", own)).unwrap();
    std::fs::write(instances.join("b.json"), "not json").unwrap();
    assert_eq!(registered(&home).len(), 1);
}

#[test]
fn a_prompt_goes_in_once_under_its_own_id_and_names_no_client() {
    let (_temp, home) = kimi_home();
    let stand_in = StandIn::start(&home, "kimi-code-desktop", stand_in::desktop);
    let server = Server::find(&home, WAIT).unwrap();
    assert_eq!(
        server.prompt("session_1", "agent-hud-r1", "hello"),
        Ok(Sent::Running)
    );
    let sent = stand_in.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].path, "/api/v1/sessions/session_1/prompts");
    assert_eq!(sent[0].body["prompt_id"], "agent-hud-r1");
    assert!(sent[0].keyed && sent[0].client_headers.is_empty());
    // Never into a path of another's making.
    let refused = server.prompt("../config", "agent-hud-r2", "x");
    assert!(matches!(refused, Err(KapError::Failed(_))));
}

#[test]
fn kimis_answers_say_whether_it_went_in() {
    let answers: [((u16, Value), Result<Sent, KapError>); 7] = [
        (stand_in::ok(json!({"status": "queued"})), Ok(Sent::Queued)),
        (
            stand_in::refused(40931, "session locked"),
            Err(KapError::InUse(
                "Kimi Code said: session locked (40931)".into(),
            )),
        ),
        (
            stand_in::refused(40401, "session not found"),
            Err(KapError::Failed(
                "Kimi Code said: session not found (40401)".into(),
            )),
        ),
        (
            stand_in::refused(50000, "boom"),
            Err(KapError::Uncertain("Kimi Code said: boom (50000)".into())),
        ),
        (
            stand_in::ok(json!({"status": "failed"})),
            Err(KapError::Failed("Kimi Code did not run it".into())),
        ),
        (
            (429, json!({})),
            Err(KapError::Failed(
                "Kimi Code's server is limiting requests now".into(),
            )),
        ),
        (
            (500, json!("text")),
            Err(KapError::Uncertain(
                "Kimi Code's server answered 500 Internal Server Error with no result".into(),
            )),
        ),
    ];
    for (answer, expected) in answers {
        let (_temp, home) = kimi_home();
        let answer = std::sync::Mutex::new(Some(answer));
        let _stand_in = StandIn::start(&home, "kimi-code-desktop", move |request| {
            match request.path.as_str() {
                "/api/v1/kap.md" => (200, json!("guide")),
                _ => answer.lock().unwrap().take().unwrap(),
            }
        });
        let server = Server::find(&home, WAIT).unwrap();
        assert_eq!(server.prompt("session_1", "p", "x"), expected);
    }
}

#[test]
fn a_new_session_joins_the_workspace_of_its_folder() {
    let (temp, home) = kimi_home();
    let folder = temp.path().join("project");
    let root = folder.to_string_lossy().replace('\\', "/");
    let stand_in = StandIn::start(&home, "kimi-code-desktop", move |request| {
        match request.path.as_str() {
            "/api/v1/workspaces" => stand_in::ok(json!({"items": [
                {"id": "wd_1", "root": root, "kind": "implicit"},
                {"id": "wm_1", "root": format!("{root}/"), "kind": "managed"},
                {"id": "wm_2", "root": "/elsewhere", "kind": "managed"},
            ]})),
            _ => stand_in::desktop(request),
        }
    });
    let server = Server::find(&home, WAIT).unwrap();
    let started = server.start(&folder, "agent-hud-s1", "task").unwrap();
    assert_eq!(started.session, "session_new");
    assert_eq!(started.prompt, Ok(Sent::Running));
    let made = &stand_in.requests()[1];
    assert_eq!(made.body["workspace_id"], "wm_1");
    assert_eq!(stand_in.prompts(), [("session_new".into(), "task".into())]);
}

#[test]
fn ids_and_folders_read_as_kimi_writes_them() {
    assert_eq!(server_session("kimi:session_9:main"), "session_9");
    assert_eq!(server_session("session_9"), "session_9");
    assert_eq!(hud_session("session_9"), "kimi:session_9:main");
    assert_eq!(
        calls::folder_key("C:\\Users\\me\\repo\\"),
        calls::folder_key("C:/Users/me/repo")
    );
    assert!(calls::folder_key("C:/").ends_with(":/"));
}
