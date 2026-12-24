use super::*;

pub(super) const CODEX_WITHOUT_DESKTOP: Option<&str> = Some("cli");

// The Unix start route does not read a project catalog.
pub(super) fn mock_empty_codex_projects(_fixture: &StartFixture, _starts: &mut SessionStarts) {}

#[test]
fn a_kept_folder_is_offered_to_codex_wherever_it_is() {
    use super::kept::{folders, kept};
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    // Outside the folders Claude Code trusts, and used by no session.
    let outside = fixture.root.join("outside");
    fs::create_dir_all(&outside).unwrap(); // plain directory
    let written = outside.to_string_lossy().into_owned();
    let offers = starts.offers_kept(&[], By::Agent, &kept(&[&written, "~/gone"]));
    assert_eq!(
        folders(&offers, Provider::Codex),
        std::slice::from_ref(&written)
    );
    assert!(folders(&offers, Provider::Claude).is_empty());
}

/// A stand-in `codex app-server` at the fixture's Codex: it starts a thread
/// and queues a message, logging each request it is sent.
fn codex_app_server(fixture: &StartFixture) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let log = fixture.root.join("app-server.log");
    let script = fixture.root.join("bin/codex");
    fs::write(
        &script,
        format!(
            r#"#!/usr/bin/env python3
import json, sys
log = open({log:?}, "a")
for line in sys.stdin:
    message = json.loads(line)
    if "id" not in message:
        continue
    log.write(json.dumps(message) + "\n")
    log.flush()
    if message["method"] in ("thread/start", "thread/resume"):
        reply = {{"result": {{"thread": {{"id": "{THREAD}"}}}}}}
    elif message["method"] == "turn/start":
        reply = {{"result": {{"turn": {{"id":"live"}}}}}}
    elif message["method"] == "turn/steer":
        reply = {{"result": {{"turnId":"live"}}}}
    elif message["method"] == "turn/interrupt":
        print(json.dumps({{"method":"turn/completed","params":{{"threadId":"{THREAD}","turn":{{"id":"live","status":"interrupted"}}}}}}),flush=True)
        reply = {{"result": {{}}}}
    elif message["method"] == "thread/queue/add":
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
    log
}
const THREAD: &str = "11111111-2222-4333-8444-555555555555";

fn requests(log: &Path, method: &str) -> Vec<Value> {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| line["method"] == method)
        .collect()
}

/// A new Codex thread starts with the permission level's approval policy
/// and sandbox, and its first message goes the way any message does: with
/// the CLI by default even when Desktop is present, or through the
/// desktop queue when explicitly requested.
#[test]
fn a_codex_start_keeps_the_cli_turn_or_uses_the_desktop_queue() {
    for (app, managed) in [(false, false), (true, false), (false, true)] {
        let fixture = StartFixture::new();
        let log = codex_app_server(&fixture);
        fixture.install("Codex.app", false, true);
        let mut starts = fixture.starts();
        let offers = starts.update_offers(&[]);
        let request = StartRequest {
            provider: Provider::Codex,
            app: if managed {
                Some(StartApp::Cli)
            } else {
                app.then_some(StartApp::Desktop)
            },
            model: (!app).then(|| "model".to_string()),
            folder: String::new(),
            ..fixture.request()
        };
        let launch = |request| {
            if managed {
                starts.start_managed(request, &offers, By::Remote)
            } else {
                starts.start(request)
            }
        };
        let receipt = launch(request.clone()).unwrap();
        assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
        assert_eq!(receipt.thread_id.as_deref(), Some(THREAD));
        use agent_hud_agents::brand::Means;
        let expected = if app { Means::Queue } else { Means::Run };
        assert_eq!(receipt.channel, Some(expected));
        assert_eq!(launch(request).unwrap().channel, receipt.channel);
        assert_eq!(requests(&log, "thread/start").len(), 1);
        let started = requests(&log, "thread/start");
        assert_eq!(started[0]["params"]["approvalPolicy"], "on-request");
        assert_eq!(started[0]["params"]["sandbox"], "workspace-write");
        if !app {
            assert_eq!(started[0]["params"]["model"], "model");
        }
        let launches = fixture.fake.launches();
        let queued = requests(&log, "thread/queue/add");
        if app {
            assert!(launches.is_empty());
            assert_eq!(queued.len(), 1);
            assert_eq!(queued[0]["params"]["threadId"], THREAD);
            assert_eq!(
                fixture.fake.opened(),
                [format!("codex://threads/wake/{THREAD}")]
            );
        } else {
            assert!(queued.is_empty());
            assert!(launches.is_empty());
            assert_eq!(
                requests(&log, "turn/start")[0]["params"]["input"][0]["text"],
                fixture.request().text
            );
            let data = &starts.config.codex_data;
            let mut request = SendRequest {
                provider: Provider::Codex,
                session_id: THREAD.into(),
                request_id: "control".into(),
                text: "change".into(),
                operation: Operation::Steer,
                form: PromptForm::Own,
                expected_turn_id: Some("old".into()),
                model: None,
                reasoning_effort: None,
                permission: None,
                images: vec![],
            };
            assert!(codex::managed::control(data, &request).is_err());
            request.expected_turn_id = Some("live".into());
            codex::managed::control(data, &request).unwrap();
            assert_eq!(requests(&log, "turn/steer").len(), 1);
            request.operation = Operation::Interrupt;
            codex::managed::control(data, &request).unwrap();
            assert!(codex::managed::current(data, THREAD).is_none());
            let route = codex::QueueRoute {
                executable: starts.config.codex(),
                environment: Default::default(),
                applications: vec![],
            };
            let target = SessionTarget {
                provider: Provider::Codex,
                session_id: THREAD.into(),
                thread_id: Some(THREAD.into()),
                parent_id: None,
            };
            let mut next = request.clone();
            next.operation = Operation::Automatic;
            next.expected_turn_id = None;
            next.model = Some("model".into());
            next.reasoning_effort = Some("low".into());
            next.permission = Some("read-only".into());
            let receipt = codex::deliver_own(data, &target, &next, Some(&route), None).unwrap();
            assert_eq!(receipt.turn_id.as_deref(), Some("live"));
            let params = &requests(&log, "thread/resume")[0]["params"];
            assert_eq!(params["sandbox"], "read-only");
            assert_eq!(params["approvalPolicy"], "on-request");
            assert_eq!(params["model"], "model");
            assert_eq!(params["config"]["model_reasoning_effort"], "low");
            codex::managed::control(data, &request).unwrap();
            assert_eq!(
                requests(&log, "turn/interrupt")[0]["params"]["turnId"],
                "live"
            );
        }
    }
}
