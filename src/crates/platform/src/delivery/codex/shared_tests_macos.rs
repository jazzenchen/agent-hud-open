use super::*;
use crate::delivery::{codex::managed, PromptForm};
use tungstenite::Message;

static SHARE_TEST: Mutex<()> = Mutex::new(());

const THREAD: &str = "0194ce37-d060-719a-9242-5063f9c304ab";

#[test]
fn desktop_address_is_a_local_socket_with_an_unambiguous_rpc_path() {
    assert_eq!(
        url(Path::new("/Users/me/.codex")).unwrap(),
        "ws+unix://localhost/Users/me/.codex/app-server-control/app-server-control.sock:/rpc"
    );
    for invalid in [
        "relative",
        "/tmp/not:a-socket",
        "/tmp/space here",
        "/tmp/path#fragment",
    ] {
        assert!(url(Path::new(invalid)).is_err());
    }
}

fn request(thread: &str, turn: &str) -> SendRequest {
    SendRequest {
        provider: Provider::Codex,
        session_id: thread.into(),
        request_id: "control".into(),
        operation: Operation::Steer,
        expected_turn_id: Some(turn.to_owned()),
        text: "Please adjust the current answer".into(),
        form: PromptForm::Own,
        model: None,
        permission: None,
        reasoning_effort: None,
        images: vec![],
    }
}

#[test]
fn no_control_on_an_unshared_profile() {
    let profile = tempfile::tempdir().unwrap();
    assert!(connect(profile.path(), TIMEOUT).is_none());
    assert!(matches!(
        managed::control(profile.path(), &request(THREAD, "old")),
        Err(Failure::Rejected(_))
    ));
}

#[test]
fn local_socket_reads_only_loaded_turn_metadata_and_closes_only_its_connection() {
    use std::os::unix::net::UnixListener;
    let profile = tempfile::tempdir_in("/private/tmp").unwrap();
    let path = socket(profile.path());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    let serving = std::thread::spawn(move || {
        for state in ["inProgress", "completed"] {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            loop {
                let Message::Text(text) = ws.read().unwrap() else {
                    break;
                };
                let req: Value = serde_json::from_str(&text).unwrap();
                let result = match req["method"].as_str().unwrap() {
                    "initialize" => json!({}),
                    "initialized" => continue,
                    "thread/loaded/list" => json!({"data":[THREAD]}),
                    "thread/turns/list" => {
                        assert_eq!(req["params"]["threadId"], THREAD);
                        assert_eq!(req["params"]["itemsView"], "notLoaded");
                        json!({"data":[{"id":"one","status":state}]})
                    }
                    other => panic!("unexpected RPC: {other}"),
                };
                ws.send(Message::Text(
                    json!({"id":req["id"],"result":result}).to_string().into(),
                ))
                .unwrap();
            }
        }
    });
    for expected in [Some("one"), None] {
        let mut server = open(profile.path(), TIMEOUT).unwrap();
        let loaded = loaded_ids(&mut server).unwrap();
        let snapshot = refresh(&mut server, loaded).unwrap();
        assert_eq!(snapshot.turns.get(THREAD).map(String::as_str), expected);
        server.finish();
    }
    serving.join().unwrap();
}

// Opt-in fixture with a local SSE model and disposable CODEX_HOME. The
// other client starts a turn first, then controls a turn started here.
#[test]
#[ignore = "requires two-client local mock Codex fixture"]
fn shared_codex_bidirectional_fixture() {
    let home = crate::clients::codex::data_directory().unwrap();
    let temp = PathBuf::from(std::env::var_os("HUD_SHARED_CODEX_FIXTURE").unwrap());
    assert_eq!(home, temp.join(".codex"));
    assert!(temp.starts_with("/private/tmp") && temp.join("initial.json").is_file());
    let initial: Value =
        serde_json::from_slice(&std::fs::read(temp.join("initial.json")).unwrap()).unwrap();
    let thread = initial["thread"].as_str().unwrap();
    let turn = initial["turn"].as_str().unwrap();
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            stop_codex_sharing();
        }
    }
    let _guard = Guard;
    configure_codex_sharing(true).unwrap();
    assert_eq!(launchctl(&["getenv", KEY]).unwrap(), url(&home).unwrap());
    let until = Instant::now() + Duration::from_secs(20);
    while current(&home, thread).is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(managed::current(&home, thread).as_deref(), Some(turn));
    assert!(managed::control(&home, &request(thread, "wrong-turn")).is_err());
    let clients = LocalClients::new(
        LocalClientPaths {
            claude_channel: temp.join("claude"),
            codex_data: home.clone(),
            receipts: temp.join("receipts"),
        },
        vec![SessionTarget {
            provider: Provider::Codex,
            session_id: thread.into(),
            thread_id: Some(thread.into()),
            parent_id: None,
        }],
    )
    .unwrap();
    let controls = clients.turn_controls(Provider::Codex, thread);
    assert!(controls.steer && controls.stop);
    assert!(clients.can_reply_in_turn(Provider::Codex, THREAD, "desktop-turn", By::Remote));
    assert!(!clients.can_reply_in_turn(Provider::Codex, THREAD, "old-turn", By::Remote));
    assert!(!clients.can_reply_in_turn(Provider::Codex, THREAD, "desktop-turn", By::Agent));
    let mut control = request(thread, turn);
    assert_eq!(
        clients.send(control.clone()).unwrap().state,
        DeliveryState::Steered
    );
    control.request_id = "stop-shared".into();
    control.operation = Operation::Interrupt;
    control.text.clear();
    assert_eq!(
        clients.send(control).unwrap().state,
        DeliveryState::Interrupted
    );
    let mut server =
        StdioServer::for_turn(Path::new("/no/stdio"), &home, &Default::default(), TIMEOUT).unwrap();
    let started = server
        .mutation(
            "thread/start",
            json!({"cwd":temp,"sandbox":"read-only","approvalPolicy":"on-request"}),
        )
        .unwrap();
    let second = started["thread"]["id"].as_str().unwrap();
    let id = managed::start(server, &home, second, "HUD_SHARE_SECOND", None).unwrap();
    std::fs::write(
        temp.join("second.json"),
        json!({"thread":second,"turn":id}).to_string(),
    )
    .unwrap();
    let until = Instant::now() + Duration::from_secs(40);
    while managed::current(&home, second).is_some() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(managed::current(&home, second), None);
    stop_codex_sharing();
    assert!(launchctl(&["getenv", KEY]).unwrap().is_empty());
    assert!(connect(&home, TIMEOUT).is_none());
    assert!(open(&home, TIMEOUT).is_ok());
}

/// Desktop already runs this turn. No HUD writer, takeover, daemon start,
/// login environment change, or real Codex profile participates.
#[test]
fn desktop_only_shared_turn_accepts_remote_steer_and_stop_without_takeover() {
    let _serial = SHARE_TEST.lock().unwrap();
    use std::os::unix::net::UnixListener;
    let temp = tempfile::tempdir_in("/private/tmp").unwrap();
    let home = temp.path().join("profile");
    let path = socket(&home);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let listener = UnixListener::bind(path).unwrap();
    let serving = std::thread::spawn(move || {
        let mut mutations = vec![];
        for connection in 0..3 {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            while let Ok(Message::Text(text)) = ws.read() {
                let req: Value = serde_json::from_str(&text).unwrap();
                let params = &req["params"];
                let result = match req["method"].as_str().unwrap() {
                    "initialize" => json!({}),
                    "initialized" => continue,
                    "thread/loaded/list" => json!({"data":[THREAD]}),
                    "thread/turns/list" => {
                        assert_eq!(params["threadId"], THREAD);
                        assert_eq!(params["itemsView"], "notLoaded");
                        let status = if mutations.len() == 2 {
                            "interrupted"
                        } else {
                            "inProgress"
                        };
                        json!({"data":[{"id":"desktop-turn","status":status}]})
                    }
                    "turn/steer" => {
                        assert_eq!(connection, 1);
                        assert_eq!(params["threadId"], THREAD);
                        assert_eq!(params["expectedTurnId"], "desktop-turn");
                        mutations.push("steer");
                        json!({"turnId":"desktop-turn"})
                    }
                    "turn/interrupt" => {
                        assert_eq!(connection, 2);
                        assert_eq!(params, &json!({"threadId":THREAD,"turnId":"desktop-turn"}));
                        mutations.push("stop");
                        json!({})
                    }
                    other => panic!("unexpected RPC: {other}"),
                };
                ws.send(Message::Text(
                    json!({"id":req["id"],"result":result}).to_string().into(),
                ))
                .unwrap();
            }
        }
        mutations
    });

    let mut observer = open(&home, TIMEOUT).unwrap();
    let ids = loaded_ids(&mut observer).unwrap();
    let seen = refresh(&mut observer, ids).unwrap();
    observer.finish();
    let shared = Arc::new(Share {
        data: home.clone(),
        seen: Mutex::new(seen),
        published: false,
    });
    let _guard = activate(shared.clone());
    let clients = LocalClients::new(
        LocalClientPaths {
            claude_channel: temp.path().join("claude"),
            codex_data: home.clone(),
            receipts: temp.path().join("receipts"),
        },
        vec![SessionTarget {
            provider: Provider::Codex,
            session_id: THREAD.into(),
            thread_id: Some(THREAD.into()),
            parent_id: None,
        }],
    )
    .unwrap();
    assert!(!clients.taken_over(Provider::Codex, THREAD));
    assert_eq!(clients.codex_turn(THREAD).as_deref(), Some("desktop-turn"));
    assert_eq!(clients.codex_turns()[THREAD], "desktop-turn");
    let card = json!({"source":"codex","sessionId":THREAD,"computerUseTurnId":"desktop-turn"});
    assert!(clients.can_answer_request(&card, By::Remote));
    assert!(!clients.can_answer_request(&card, By::Agent));
    let controls = clients.turn_controls(Provider::Codex, THREAD);
    assert!(controls.steer && controls.stop);
    assert!(clients.can_reply_in_turn(Provider::Codex, THREAD, "desktop-turn", By::Remote));
    assert!(!clients.can_reply_in_turn(Provider::Codex, THREAD, "old-turn", By::Remote));
    assert!(!clients.can_reply_in_turn(Provider::Codex, THREAD, "desktop-turn", By::Agent));
    assert!(managed::control(&home, &request(THREAD, "old")).is_err());
    let remote = Asked {
        by: By::Remote,
        agent: None,
    };
    let mut control = request(THREAD, "desktop-turn");
    assert_eq!(
        clients
            .send_as(control.clone(), remote, SystemTime::now())
            .unwrap()
            .state,
        DeliveryState::Steered
    );
    control.request_id = "stop".into();
    control.operation = Operation::Interrupt;
    control.text.clear();
    assert_eq!(
        clients
            .send_as(control, remote, SystemTime::now())
            .unwrap()
            .state,
        DeliveryState::Interrupted
    );
    assert_eq!(serving.join().unwrap(), ["steer", "stop"]);
    shared.seen.lock().unwrap().turns.clear();
    assert!(!clients.can_answer_request(&card, By::Remote));
    assert!(!clients.can_reply_in_turn(Provider::Codex, THREAD, "desktop-turn", By::Remote));
    assert_eq!(
        clients.turn_controls(Provider::Codex, THREAD),
        TurnControls::default()
    );
}

struct ShareGuard;
impl Drop for ShareGuard {
    fn drop(&mut self) {
        SHARING.lock().unwrap().active = None;
    }
}
fn activate(shared: Arc<Share>) -> ShareGuard {
    let mut state = SHARING.lock().unwrap();
    assert!(state.active.is_none());
    state.active = Some(shared);
    ShareGuard
}

#[test]
fn desktop_model_starts_one_turn_on_the_shared_socket() {
    use crate::delivery::{fixtures::StartFixture, StartApp};
    use std::os::unix::net::UnixListener;
    let _serial = SHARE_TEST.lock().unwrap();
    let fixture = StartFixture::new();
    fixture.codex_app_server();
    fixture.install("Codex.app", false, true);
    let home = fixture.config().codex_data;
    let mut starts = fixture.starts();
    starts.update_offers(&[json!({"source":"codex","cwd":"~/project"})]);
    assert!(!starts.model_at_start_in(Provider::Codex, true));
    let path = socket(&home);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let listener = UnixListener::bind(path).unwrap();
    let _guard = activate(Arc::new(Share {
        data: home,
        seen: Mutex::default(),
        published: false,
    }));
    assert!(starts.model_at_start_in(Provider::Codex, true));
    assert!(starts.effort_at_start_in(Provider::Codex, true));
    let serving = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let mut calls = vec![];
        while let Ok(Message::Text(text)) = ws.read() {
            let req: Value = serde_json::from_str(&text).unwrap();
            let method = req["method"].as_str().unwrap();
            let result = match method {
                "initialize" => json!({}),
                "initialized" => continue,
                "thread/start" => {
                    assert_eq!(req["params"]["model"], "model");
                    assert_eq!(req["params"]["serviceTier"], "priority");
                    assert_eq!(req["params"]["config"]["model_reasoning_effort"], "low");
                    json!({"thread":{"id":THREAD},"serviceTier":"priority"})
                }
                "thread/name/set" => json!({}),
                "turn/start" => {
                    assert_eq!(req["params"]["threadId"], THREAD);
                    json!({"turn":{"id":"shared-start"}})
                }
                other => panic!("unexpected RPC: {other}"),
            };
            calls.push(method.to_owned());
            ws.send(Message::Text(
                json!({"id":req["id"],"result":result}).to_string().into(),
            ))
            .unwrap();
            if method == "turn/start" {
                break;
            }
        }
        calls
    });
    let mut request = fixture.request();
    request.provider = Provider::Codex;
    request.folder.clear();
    request.app = Some(StartApp::Desktop);
    request.model = Some(
        serde_json::from_value(json!({"id":"model","parameters":{"serviceTier":"priority"}}))
            .unwrap(),
    );
    request.reasoning_effort = Some("low".into());
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    assert_eq!(
        serving.join().unwrap(),
        [
            "initialize",
            "thread/start",
            "thread/name/set",
            "turn/start"
        ]
    );
    assert_eq!(
        fixture.fake.opened(),
        [format!("codex://threads/wake/{THREAD}")]
    );
}
