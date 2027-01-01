//! The test binary stands in for the proxy. No Codex installation, user
//! profile, or listening socket is involved.
use super::*;
use tungstenite::{
    handshake::server::{Callback, ErrorResponse, Request, Response},
    Message,
};

const CHILD: &str = "AGENT_HUD_TEST_CODEX_PROXY";
const TIMEOUT: Duration = Duration::from_secs(10);

#[test]
fn daemon_start_only_recommends_a_fix_for_a_confirmed_cause() {
    let mut output = process::ProcessOutput {
        code: Some(1),
        stdout: Vec::new(),
        stderr: b"WARNING: C:\\private\\profile\r\nError: start the Windows daemon from a non-elevated terminal; shared clients must not inherit administrator privileges\r\n".to_vec(),
        timed_out: false,
    };
    let elevated = check_start(&output).unwrap_err();
    assert_eq!(elevated, tr!("Codex won't start sharing with administrator privileges. Run Agent HUD and Codex as a standard Windows user."));
    output.stderr = b"error: unrecognized subcommand 'daemon'".to_vec();
    assert_eq!(check_start(&output).unwrap_err(), tr!("This Codex CLI does not support sharing. Update Codex or choose a newer CLI in Settings."));
    output.stderr = b"Error: could not open C:\\private\\profile".to_vec();
    assert_eq!(
        check_start(&output).unwrap_err(),
        tr!("Could not connect to the Codex sharing service. Try again.")
    );
    output.timed_out = true;
    assert_eq!(
        check_start(&output).unwrap_err(),
        tr!("Starting the Codex sharing service timed out. Try again.")
    );
    output.timed_out = false;
    output.code = Some(0);
    assert!(check_start(&output).is_ok());
}

struct StdioStream;
impl Read for StdioStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        io::stdin().read(buf)
    }
}
impl Write for StdioStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        io::stdout().write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        io::stdout().flush()
    }
}

struct RpcUpgrade;
impl Callback for RpcUpgrade {
    fn on_request(
        self,
        request: &Request,
        response: Response,
    ) -> std::result::Result<Response, ErrorResponse> {
        assert_eq!(request.uri().path(), "/rpc");
        Ok(response)
    }
}

#[test]
fn proxy_child() {
    let Ok(mode) = std::env::var(CHILD) else {
        return;
    };
    assert_eq!(
        std::env::var_os("CODEX_HOME"),
        std::env::var_os("EXPECTED_PROFILE")
    );
    // Separate libtest's banner from the raw byte stream.
    io::stdout().write_all(&[0]).unwrap();
    io::stdout().flush().unwrap();
    if mode == "hang" {
        thread::sleep(Duration::from_secs(60));
        return;
    }
    let mut socket = tungstenite::accept_hdr(StdioStream, RpcUpgrade).unwrap();
    let mut exchange = |expected: &str, params: Option<Value>, result: Value| {
        let message = socket.read().unwrap();
        let request: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
        assert_eq!(request["method"], expected);
        if let Some(params) = params {
            assert_eq!(request["params"], params);
        }
        if expected == "initialized" {
            return;
        }
        if mode == "rpc" && expected == "thread/loaded/list" {
            socket.send(Message::Ping(vec![1, 2].into())).unwrap();
        }
        let reply = json!({"id": request["id"], "result": result});
        socket
            .send(Message::Text(reply.to_string().into()))
            .unwrap();
    };
    exchange("initialize", None, json!({}));
    exchange("initialized", None, Value::Null);
    if mode == "drop-resume" || mode == "drop-start" {
        let params = json!({"threadId":THREAD,"excludeTurns":true});
        if mode == "drop-resume" {
            let req: Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(req["method"], "thread/resume");
            assert_eq!(req["params"], params);
        } else {
            exchange(
                "thread/resume",
                Some(params),
                json!({"thread":{"id":THREAD}}),
            );
            let req: Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(req["method"], "turn/start");
        }
        socket.close(None).unwrap();
    } else if mode == "queue" {
        let first = json!({"threadId":THREAD,"cursor":null,"limit":100});
        let mine = json!({"id":"q2","clientUserMessageId":"agent-hud:mine"});
        let other = json!({"id":"q1","clientUserMessageId":"agent-hud:other"});
        // Absent and ambiguous identities must not cause a delete.
        for entries in [json!([other]), json!([mine, mine])] {
            exchange(
                "thread/queue/list",
                Some(first.clone()),
                json!({"data":entries}),
            );
        }
        for deleted in [false, true] {
            exchange(
                "thread/queue/list",
                Some(first.clone()),
                json!({"data":[other],"nextCursor":"more"}),
            );
            exchange(
                "thread/queue/list",
                Some(json!({"threadId":THREAD,"cursor":"more","limit":100})),
                json!({"data":[mine]}),
            );
            exchange(
                "thread/queue/delete",
                Some(json!({"threadId":THREAD,"queuedSubmissionId":"q2"})),
                json!({"deleted":deleted}),
            );
        }
    } else if mode == "controls" {
        exercise_controls(|method, params, result| exchange(method, Some(params), result));
    } else {
        // Span multiple reads of the child pipe, including UTF-8.
        exchange(
            "thread/loaded/list",
            None,
            json!({"data":["消息".repeat(10_000)]}),
        );
    }
    thread::sleep(Duration::from_secs(60));
}

fn stand_in(mode: &str, data: &Path) -> Proxy {
    let name = format!(
        "{}::proxy_child",
        module_path!().split_once("::").unwrap().1
    );
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", &name, "--nocapture"])
        .env(CHILD, mode)
        .env("EXPECTED_PROFILE", data);
    let mut pipe = Proxy::start(cmd, data, TIMEOUT).unwrap();
    let mut byte = [1];
    while byte[0] != 0 {
        pipe.read_exact(&mut byte).unwrap();
    }
    pipe
}

#[test]
fn proxy_uses_the_selected_program_and_requires_an_absolute_profile() {
    let exe = std::env::current_exe().unwrap();
    let cmd = command(&exe).unwrap();
    assert_eq!(cmd.get_program(), exe);
    assert!(cmd.get_args().eq(["app-server", "proxy"]));
    assert!(command(Path::new("codex")).is_err());
    assert!(matches!(
        frames(Path::new("relative"), TIMEOUT),
        Err(Failure::InvalidInput(_))
    ));
}

#[test]
fn proxy_upgrades_and_exchanges_rpc_until_its_connection_closes() {
    let temp = tempfile::tempdir().unwrap();
    let pipe = stand_in("rpc", &temp.path().join("Codex 数据"));
    let pid = pipe.child.id() as i32;
    let frames = ws::connect(pipe, Proxy::set_deadline).unwrap();
    let mut server = StdioServer::connected(frames, TIMEOUT).unwrap();
    assert!(server.frame(Duration::from_millis(50)).unwrap().is_none());
    let response = server.request("thread/loaded/list", json!({})).unwrap();
    assert_eq!(response["data"][0], "消息".repeat(10_000));
    server.finish();
    assert!(!crate::os::process_runs(pid, None));
}

#[test]
fn proxy_reaps_a_stalled_handshake_and_a_blocked_writer() {
    let temp = tempfile::tempdir().unwrap();
    let short = Duration::from_millis(150);
    let mut pipe = stand_in("hang", temp.path());
    let pid = pipe.child.id() as i32;
    pipe.set_deadline(Instant::now() + short);
    let start = Instant::now();
    assert!(matches!(
        ws::connect(pipe, Proxy::set_deadline),
        Err(Failure::TimedOut)
    ));
    assert!(start.elapsed() < TIMEOUT);
    assert!(!crate::os::process_runs(pid, None));

    let mut pipe = stand_in("hang", temp.path());
    let payload = vec![0; 4 * 1024 * 1024];
    let start = Instant::now();
    pipe.set_deadline(start + short);
    assert_eq!(
        pipe.write_all(&payload).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
    assert!(start.elapsed() < TIMEOUT);
    assert!(pipe.child.try_wait().unwrap().is_some());
    assert_eq!(
        pipe.write_all(b"retry").unwrap_err().kind(),
        io::ErrorKind::BrokenPipe
    );
}

const THREAD: &str = "0194ce37-d060-719a-9242-5063f9c304ab";
const DONE: &str = "0194ce37-d060-719a-9242-5063f9c304ac";
const STEER: &str = "请检查刚刚的修改。";

// The daemon expects exactly this conversation. A mutation when the turn
// is stale, a resume or a request for message contents fails the test.
fn exercise_controls(mut exchange: impl FnMut(&str, Value, Value)) {
    let loaded = || {
        (
            "thread/loaded/list",
            json!({"limit":100,"cursor":null}),
            json!({"data":[THREAD, DONE, "invalid"]}),
        )
    };
    let latest = |thread: &str, state: &str| {
        (
            "thread/turns/list",
            json!({"threadId":thread,"limit":1,"sortDirection":"desc","itemsView":"notLoaded"}),
            json!({"data":[{"id":"current","status":state}]}),
        )
    };
    for (method, params, result) in [
        loaded(),
        latest(THREAD, "inProgress"),
        latest(DONE, "completed"),
        // The thread moved to a different server after the snapshot.
        (
            "thread/loaded/list",
            json!({"limit":100,"cursor":null}),
            json!({"data":[DONE]}),
        ),
        // The caller has stale information for both of these attempts.
        loaded(),
        latest(THREAD, "inProgress"),
        loaded(),
        latest(DONE, "completed"),
        loaded(),
        latest(THREAD, "inProgress"),
        (
            "turn/steer",
            json!({"threadId":THREAD,"expectedTurnId":"current",
                   "input":[{"type":"text","text":STEER}]}),
            json!({"turnId":"current"}),
        ),
        loaded(),
        latest(THREAD, "inProgress"),
        (
            "turn/interrupt",
            json!({"threadId":THREAD,"turnId":"current"}),
            json!({}),
        ),
        // Acknowledgement alone is not confirmation that the turn stopped.
        latest(THREAD, "inProgress"),
        latest(THREAD, "interrupted"),
        loaded(),
        latest(THREAD, "interrupted"),
        latest(DONE, "completed"),
    ] {
        exchange(method, params, result);
    }
}

#[test]
fn shared_proxy_controls_only_the_requested_live_turn_and_confirms_interrupt() {
    let temp = tempfile::tempdir().unwrap();
    let pipe = stand_in("controls", temp.path());
    let frames = ws::connect(pipe, Proxy::set_deadline).unwrap();
    let mut server = StdioServer::connected(frames, TIMEOUT).unwrap();
    let ids = loaded_ids(&mut server).unwrap();
    let seen = refresh(&mut server, ids).unwrap();
    assert_eq!(seen.loaded, BTreeSet::from([THREAD.into(), DONE.into()]));
    assert_eq!(
        seen.turns,
        BTreeMap::from([(THREAD.into(), "current".into())])
    );

    let mut request = SendRequest {
        provider: Provider::Codex,
        session_id: THREAD.into(),
        request_id: "control".into(),
        operation: Operation::Interrupt,
        expected_turn_id: Some("current".into()),
        text: String::new(),
        form: PromptForm::Own,
        model: None,
        permission: None,
        reasoning_effort: None,
        images: vec![],
    };
    let rejected = Err(Failure::Rejected("staleTurn".into()));
    assert_eq!(control_on(&mut server, &request), rejected);
    request.expected_turn_id = Some("previous".into());
    assert_eq!(control_on(&mut server, &request), rejected);
    request.session_id = DONE.into();
    request.expected_turn_id = Some("current".into());
    request.operation = Operation::Steer;
    request.text = STEER.into();
    assert_eq!(control_on(&mut server, &request), rejected);

    request.session_id = THREAD.into();
    assert_eq!(control_on(&mut server, &request).unwrap(), "current");
    request.operation = Operation::Interrupt;
    request.text.clear();
    assert_eq!(control_on(&mut server, &request).unwrap(), "current");
    let ids = loaded_ids(&mut server).unwrap();
    let after = refresh(&mut server, ids).unwrap();
    assert_eq!(after.loaded, seen.loaded);
    assert!(after.turns.is_empty());
}

#[test]
fn shared_queue_releases_only_the_confirmed_submission() {
    let temp = tempfile::tempdir().unwrap();
    let frames = ws::connect(stand_in("queue", temp.path()), Proxy::set_deadline).unwrap();
    let mut server = StdioServer::connected(frames, TIMEOUT).unwrap();
    for expected in [
        TakenBack::Unknown,
        TakenBack::Unknown,
        TakenBack::Unknown,
        TakenBack::Yes,
    ] {
        assert_eq!(
            withdraw_on(&mut server, THREAD, "agent-hud:mine").unwrap(),
            expected
        );
    }
}

#[test]
fn reconnect_before_start_but_never_replay_an_unconfirmed_turn() {
    let temp = tempfile::tempdir().unwrap();
    let connect = |mode| {
        let frames = ws::connect(stand_in(mode, temp.path()), Proxy::set_deadline)?;
        StdioServer::connected(frames, TIMEOUT)
    };
    let mut server = connect("drop-resume").unwrap();
    let params = json!({"threadId":THREAD, "excludeTurns":true});
    let resumed = server
        .resume_thread(params.clone(), |_| Some(connect("drop-start")))
        .unwrap();
    assert_eq!(resumed["thread"]["id"], THREAD);
    assert_eq!(
        server.mutation("turn/start", json!({"threadId":THREAD})),
        Err(Failure::AcceptanceUncertain)
    );
    let mut server = connect("drop-resume").unwrap();
    assert!(matches!(
        server.resume_thread(params, |_| Some(connect("drop-resume"))),
        Err(Failure::Io(_))
    ));
}
