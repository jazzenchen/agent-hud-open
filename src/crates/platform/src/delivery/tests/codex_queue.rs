//! A message into Codex's queue through a short-lived app-server: which
//! copy queues it (the apps' own before the person's, the next copy when
//! one has no queue, agent-hud-open#248), and who is told to run it.
use super::*;
use crate::installs::{Program, Programs, Source};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// Both stand-in app-servers use /usr/bin/env python3. The Linux Python
/// image installs it in /usr/local/bin. Keep the user's PATH out of tests.
pub(super) fn codex_stub_environment() -> std::collections::BTreeMap<String, String> {
    [("PATH".into(), "/usr/bin:/bin:/usr/local/bin".into())].into()
}

fn copy(path: &str, source: Source) -> Program {
    Program {
        path: PathBuf::from(path),
        source,
    }
}

#[test]
fn the_apps_own_codex_queues_before_the_persons_older_one() {
    let found = Programs {
        found: vec![
            copy("local/bin/codex", Source::Folder),
            copy("homebrew/bin/codex", Source::Path),
            copy("ChatGPT.app/codex-cli/bin/codex", Source::App),
        ],
        ..Programs::default()
    };
    assert_eq!(
        codex::queue_order(found),
        [
            "ChatGPT.app/codex-cli/bin/codex",
            "local/bin/codex",
            "homebrew/bin/codex"
        ]
        .map(PathBuf::from)
    );
    // A path set in Settings is the only copy the record gives, and it stays.
    let written = Programs {
        found: vec![copy("chosen/codex", Source::Manual)],
        written: Some(PathBuf::from("chosen/codex")),
        ..Programs::default()
    };
    assert_eq!(codex::queue_order(written), [PathBuf::from("chosen/codex")]);
}

/// A stand-in `codex app-server` that answers `thread/queue/add` as `answer`
/// says, logging each call to `log`.
fn stand_in(dir: &Path, name: &str, answer: &str, log: &Path) -> PathBuf {
    let script = dir.join(name);
    fs::write(
        &script,
        format!(
            r#"#!/usr/bin/env python3
import json, sys
for line in sys.stdin:
    message = json.loads(line)
    if "id" not in message:
        continue
    if message["method"] == "thread/queue/add":
        open({log:?}, "a").write({name:?} + "\n")
        reply = {answer}
    else:
        reply = {{"result": {{}}}}
    reply["id"] = message["id"]
    print(json.dumps(reply), flush=True)
"#,
            log = log.to_string_lossy(),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

const NO_QUEUE: &str = r#"{"error": {"code": -32600, "message": "Invalid request: unknown variant `thread/queue/add`, expected one of `initialize`, `thread/start`"}}"#;
const QUEUED: &str = r#"{"result": {"queuedSubmission": {"id": "q1"}}}"#;

#[test]
fn another_messages_receipt_never_confirms_or_requeues_this_message() {
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("bin");
    crate::os::private_directory(&bin).unwrap();
    let log = bin.join("calls.log");
    let other = stand_in(
        &bin,
        "other",
        r#"{"result": {"queuedSubmission": {"id": "q1", "clientUserMessageId": "agent-hud:other"}}}"#,
        &log,
    );
    let next = stand_in(&bin, "next", QUEUED, &log);
    let result = codex::enqueue_through(
        &[other, next],
        &codex_stub_environment(),
        &temp.path().join("data"),
        json!({"threadId": THREAD, "clientUserMessageId":"agent-hud:mine", "input":[]}),
        Duration::from_secs(10),
        None,
    );
    assert_eq!(result, Err(Failure::AcceptanceUncertain));
    assert_eq!(fs::read_to_string(&log).unwrap(), "other\n");
}

#[test]
fn a_codex_without_a_queue_gives_way_to_the_next_copy() {
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("bin");
    fs::create_dir_all(&bin).unwrap(); // plain directory
    let log = bin.join("calls.log");
    let old = stand_in(&bin, "old", NO_QUEUE, &log);
    let new = stand_in(&bin, "new", QUEUED, &log);
    let data = temp.path().join("data");
    let environment = codex_stub_environment();
    let params = json!({"threadId": "t", "input": []});
    let queue = |programs: &[PathBuf]| {
        codex::enqueue_through(
            programs,
            &environment,
            &data,
            params.clone(),
            Duration::from_secs(10),
            None,
        )
    };

    assert_eq!(queue(&[old.clone(), new]), Ok(()));
    assert_eq!(fs::read_to_string(&log).unwrap(), "old\nnew\n");

    // Only copies without a queue: the refusal says Codex is too old, and
    // which version it needs.
    match queue(&[old]) {
        Err(Failure::Unsupported(reason)) => {
            assert!(reason.contains("too old"), "{reason}");
            assert!(
                reason.contains(agent_hud_agents::codex::brand::QUEUE_FROM),
                "{reason}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// An update can take a copy's folder away between the lookup and the start,
/// as the Windows Store does with the version it names there: that copy
/// gives way to the next, and the send fails only when none starts
/// (agent-hud-open#277).
#[test]
fn a_codex_that_does_not_start_gives_way_to_the_next_copy() {
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("bin");
    fs::create_dir_all(&bin).unwrap(); // plain directory
    let log = bin.join("calls.log");
    let gone = temp.path().join("OpenAI.Codex_26.1201/resources/codex");
    let here = stand_in(&bin, "here", QUEUED, &log);
    let data = temp.path().join("data");
    let environment = codex_stub_environment();
    let queue = |programs: &[PathBuf]| {
        codex::enqueue_through(
            programs,
            &environment,
            &data,
            json!({"threadId": "t", "input": []}),
            Duration::from_secs(10),
            None,
        )
    };

    assert_eq!(queue(&[gone.clone(), here]), Ok(()));
    assert_eq!(fs::read_to_string(&log).unwrap(), "here\n");
    let refused = queue(&[gone]);
    assert!(matches!(refused, Err(Failure::Io(_))), "{refused:?}");
}

/// A stand-in `codex app-server` that queues every `thread/queue/add` and
/// logs each message it is sent, with the `CODEX_HOME` it runs in.
fn queueing_codex(dir: &Path, log: &Path) -> PathBuf {
    let script = dir.join("codex");
    fs::write(
        &script,
        format!(
            r#"#!/usr/bin/env python3
import json, os, sys
assert sys.argv[1:4] == ["app-server", "--listen", "stdio://"], sys.argv
log = open({log:?}, "a")
for line in sys.stdin:
    message = json.loads(line)
    log.write(json.dumps({{"message": message, "home": os.environ.get("CODEX_HOME")}}) + "\n")
    log.flush()
    if "id" not in message:
        continue
    if message["method"] == "thread/queue/add":
        reply = {{"result": {{"queuedSubmission": {{"id": "q1"}}}}}}
    else:
        reply = {{"result": {{}}}}
    reply["id"] = message["id"]
    print(json.dumps(reply), flush=True)
"#,
            log = log.to_string_lossy(),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn queued(log: &Path) -> Vec<Value> {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| line["message"]["method"] == "thread/queue/add")
        .collect()
}

/// A message goes into Codex's queue through a short-lived app-server, in
/// Codex's data folder, with Agent HUD's id for it. With the desktop app
/// here and nothing holding the thread, the app is asked to open it; a
/// thread some Codex holds is left to that Codex, and the receipt says the
/// message waits there. Without the app, a thread some Codex holds is
/// queued too, never run in `codex exec`.
#[test]
fn a_message_goes_into_codex_queue_and_the_app_is_woken_where_nobody_holds_it() {
    use crate::delivery::fixtures::FakeClaude;
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("bin");
    fs::create_dir_all(&bin).unwrap(); // plain directory
    let log = bin.join("calls.log");
    let applications = temp.path().join("Applications");
    fs::create_dir_all(applications.join("ChatGPT.app")).unwrap(); // plain directory
    let route = |app: bool| QueueRoute {
        executable: Some(queueing_codex(&bin, &log)),
        environment: codex_stub_environment(),
        applications: if app {
            vec![applications.clone()]
        } else {
            vec![temp.path().join("none")]
        },
    };
    let data = temp.path().join("data");
    let send = |route: &QueueRoute, runner: &FakeClaude| {
        codex::deliver(
            runner,
            &data,
            &target(Provider::Codex),
            &request(Provider::Codex),
            Duration::from_secs(10),
            Some(route),
        )
        .unwrap()
    };

    let runner = FakeClaude::new(temp.path().join("claude"));
    let receipt = send(&route(true), &runner);
    assert_eq!(receipt.state, DeliveryState::Queued);
    assert_eq!(
        receipt.reason.as_deref(),
        Some("Woke the thread in the Codex app")
    );
    assert_eq!(runner.opened(), [format!("codex://threads/wake/{THREAD}")]);
    let added = queued(&log);
    assert_eq!(added.len(), 1);
    assert_eq!(added[0]["home"], data.to_string_lossy().as_ref());
    assert_eq!(
        added[0]["message"]["params"],
        json!({"threadId":THREAD,"clientUserMessageId":format!("agent-hud:{REQUEST}"),"input":[{"type":"text","text":"fixture prompt only","text_elements":[]}]})
    );

    // Some Codex holds the thread: it runs the queue, with or without the
    // app. Here this test holds it, which is never named as its holder.
    let locks = data.join("thread-writer-locks");
    fs::create_dir_all(&locks).unwrap(); // plain directory
    let lock = fs::File::create(locks.join(format!("{THREAD}.lock"))).unwrap();
    lock.lock().unwrap();
    for app in [true, false] {
        let runner = FakeClaude::new(temp.path().join("claude"));
        let receipt = send(&route(app), &runner);
        assert_eq!(
            (receipt.state, receipt.reason),
            (DeliveryState::Queued, Some("heldElsewhere".to_owned()))
        );
        assert!(runner.opened().is_empty());
        assert!(runner.launches().is_empty(), "never codex exec");
    }
    assert_eq!(queued(&log).len(), 3);
    lock.unlock().unwrap();
}

#[test]
fn managed_turn_serializes_followups_and_accepts_only_matching_controls() {
    let fixture = Fixture::new();
    let paths = fixture.paths();
    let data = paths.codex_data.clone();
    let starts = paths.receipts.join("starts");
    private_dir(&starts).unwrap();
    private_dir(&data).unwrap();
    atomic_json(
        &starts.join(format!("takeover-Codex-{SESSION}.json")),
        &json!({"atMs": 1}),
    )
    .unwrap();
    let script = fixture.0.join("fake-codex");
    fs::write(
        &script,
        r#"#!/usr/bin/env python3
import fcntl, json, os, sys, time
os.chdir(os.environ["CODEX_HOME"])
os.makedirs("thread-writer-locks", exist_ok=True)
for line in sys.stdin:
    msg = json.loads(line)
    if "id" not in msg: continue
    result = {}
    method = msg["method"]
    if method in ("thread/resume", "turn/start"):
        with open("manager-cwd", "a") as out:
            print(json.dumps([method, msg["params"]["threadId"], msg["params"].get("cwd")]), file=out)
    if method == "thread/resume":
        assert msg["params"]["excludeTurns"] is True
        thread = msg["params"]["threadId"]
        lock = open("thread-writer-locks/" + thread + ".lock", "w")
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        result = {"thread":{"id":thread}}
    elif method == "turn/start":
        text = msg["params"]["input"][0]["text"]
        with open("order", "a") as out:
            print(text, file=out)
        result = {"turn":{"id":text}}
    elif method == "turn/steer":
        result = {"turnId":text}
    print(json.dumps({"id":msg["id"], "result":result}),flush=True)
    if method == "turn/start" and text != "one":
        until = time.monotonic() + 10
        while not os.path.exists(text) and time.monotonic() < until:
            time.sleep(0.02)
    elif method != "turn/interrupt": continue
    status = "interrupted" if method == "turn/interrupt" else "completed"
    print(json.dumps({"method":"turn/completed","params":{"threadId":thread,"turn":{"id":text,"status":status}}}),flush=True)
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let queue = Some(QueueRoute {
        executable: Some(script),
        environment: codex_stub_environment(),
        applications: Vec::new(),
    });
    let mut thread = target(Provider::Codex);
    thread.thread_id = Some(SESSION.into());
    let clients = Arc::new(
        LocalClients::with_transport(
            paths,
            vec![thread],
            Arc::new(NativeCodexTransport {
                queue,
                requests: None,
            }),
            Duration::from_secs(5),
        )
        .unwrap(),
    );
    let base = fixtures::StartFixture::new();
    let mut config = base.config();
    config.codex_data = data.clone();
    let starts = SessionStarts::new(config, starts).unwrap();
    let drivers = Arc::new(SessionDrivers::new(&clients, &starts));
    clients.take_over_with(&drivers);
    let now = SystemTime::now();
    let message = |id: &str| {
        let mut message = request(Provider::Codex);
        message.request_id = id.into();
        message.text = id.into();
        message.permission = Some("read-only".into());
        message
    };
    let send = |id: &str| clients.send_at(message(id), now).unwrap().state;
    let managed = |id: &str| clients.send_managed(message(id), Asked::default(), now);
    let wait_for = |order: &str| {
        let start = std::time::Instant::now();
        while fs::read_to_string(data.join("order")).unwrap_or_default() != order {
            assert!(start.elapsed() < Duration::from_secs(6), "{order}");
            clients.send_waiting(SystemTime::now());
            std::thread::sleep(Duration::from_millis(25));
        }
    };
    // The second turn must resume the same thread through the managed writer,
    // even after the first stdio server has gone away.
    fs::write(data.join("initial"), "").unwrap();
    let first = managed("initial").unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(6);
    while clients.codex_turn(SESSION).is_some() || codex::thread_open(&data, SESSION) {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(25));
    }
    // Loading the workspace between turns affects the existing thread only.
    let folder = fixture.0.join(".agenthud/workspaces/manager");
    private_dir(&folder).unwrap();
    clients.set_manager_folders(vec![(Provider::Codex, SESSION.into(), folder.clone())]);
    let next = managed("one").unwrap();
    let calls = fs::read_to_string(data.join("manager-cwd")).unwrap();
    let calls: Vec<Value> = calls
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        calls,
        [
            json!(["thread/resume", SESSION, null]),
            json!(["turn/start", SESSION, null]),
            json!(["thread/resume", SESSION, folder]),
            json!(["turn/start", SESSION, folder]),
        ]
    );
    for receipt in [first, next] {
        assert_eq!(receipt.state, DeliveryState::Started);
        assert_eq!(receipt.thread_id.as_deref(), Some(SESSION));
        assert_eq!(receipt.channel, Some(agent_hud_agents::brand::Means::Run));
    }
    assert_eq!(managed("one").unwrap().state, DeliveryState::Started);
    // The ordinary queue can try other clients later. Managed messages must never enter it.
    assert_eq!(
        managed("busy").unwrap_err().code(),
        undelivered::SESSION_BUSY
    );
    assert_eq!(send("two"), DeliveryState::Waiting);
    wait_for("initial\none\n");
    assert!(codex::thread_open(&data, SESSION));
    assert!(drivers.taken_over(Provider::Codex, SESSION));
    assert_eq!(send("three"), DeliveryState::Waiting);
    assert_eq!(send("two"), DeliveryState::Waiting);
    assert_eq!(send("withdraw"), DeliveryState::Waiting);
    assert_eq!(
        clients
            .cancel(Provider::Codex, SESSION, "withdraw")
            .unwrap()
            .state,
        DeliveryState::Cancelled
    );
    clients.send_waiting(SystemTime::now());
    assert_eq!(clients.codex_turns()[SESSION], "one");
    let controls = clients.turn_controls(Provider::Codex, SESSION);
    assert!(controls.steer && controls.stop);
    let mut control = request(Provider::Codex);
    control.form = PromptForm::Own;
    control.operation = Operation::Steer;
    let person = |by| Asked {
        by,
        agent: Some("codex"),
    };
    control.expected_turn_id = Some("initial".into());
    control.request_id = "stale".into();
    let stale = clients
        .send_as(control.clone(), person(By::Here), now)
        .unwrap();
    assert_eq!(stale.state, DeliveryState::Failed);
    assert_eq!(
        stale.reason,
        Some(Failure::Rejected("staleTurn".into()).to_string())
    );
    control.expected_turn_id = clients.codex_turn(SESSION);
    control.request_id = "steer".into();
    assert_eq!(
        clients
            .send_as(control.clone(), person(By::Here), now)
            .unwrap()
            .state,
        DeliveryState::Steered
    );
    control.request_id = "stop".into();
    control.operation = Operation::Interrupt;
    control.text.clear();
    assert_eq!(
        clients
            .send_as(control, person(By::Remote), now)
            .unwrap()
            .state,
        DeliveryState::Interrupted
    );
    assert!(clients.codex_turn(SESSION).is_none());
    assert!(!clients.codex_turns().contains_key(SESSION));
    wait_for("initial\none\ntwo\n");
    fs::write(data.join("two"), "").unwrap();
    wait_for("initial\none\ntwo\nthree\n");
    fs::write(data.join("three"), "").unwrap();
    assert_eq!(send("three"), DeliveryState::Started);
}

#[test]
fn a_warm_queue_falls_back_only_if_the_method_is_missing() {
    for (answer, expected) in [
        (NO_QUEUE, "first\nnext\n"),
        ("dict(result=dict())", "first\n"),
        ("sys.exit(0)", "first\n"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let first = stand_in(dir.path(), "first", answer, &log);
        let next = stand_in(dir.path(), "next", QUEUED, &log);
        let env = codex_stub_environment();
        let timeout = Duration::from_secs(5);
        let data = dir.path().join("data");
        let server = process::StdioServer::open(&first, &data, &env, timeout).unwrap();
        fs::remove_file(&first).unwrap();
        let result = codex::enqueue_through(
            &[first, next],
            &env,
            &data,
            json!({"threadId": THREAD, "clientUserMessageId":"agent-hud:mine", "input":[]}),
            timeout,
            Some(server),
        );
        if answer == NO_QUEUE {
            result.unwrap();
        } else {
            assert_eq!(result, Err(Failure::AcceptanceUncertain));
        }
        assert_eq!(fs::read_to_string(log).unwrap(), expected);
    }
}
