use super::*;

pub(super) const CODEX_WITHOUT_DESKTOP: Option<&str> = Some("cli");

// Unix offers read the catalog directly from the isolated fixture home.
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

impl StartFixture {
    /// A local model catalog and a stand-in for starting and resuming a thread.
    pub(in crate::delivery) fn codex_app_server(&self) -> PathBuf {
        codex_server(self, json!({"id":"q1"}), true)
    }
}

fn codex_server(fixture: &StartFixture, receipt: Value, confirm_tier: bool) -> PathBuf {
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
        reply["result"]["serviceTier"] = message["params"].get("serviceTier") if {confirm} else None
    elif message["method"] == "model/list":
        tiers = [dict(id="priority", name="Fast"), dict(id="ultrafast", name="Ultrafast")]
        model = dict(id="model", serviceTiers=tiers, supportedReasoningEfforts=[dict(reasoningEffort="low")])
        reply = dict(result=dict(data=[model]))
    elif message["method"] == "project/list":
        rows = [dict(id="parent", roots=[dict(path={parent:?})])]
        for item in map(json.loads, open(log.name)):
            if item["method"] == "project/create":
                rows.append(dict(id="created", roots=item["params"]["roots"]))
        reply = dict(result=dict(data=rows, nextCursor=None))
    elif message["method"] == "project/create":
        reply = dict(result=dict(project=dict(id="created", roots=message["params"]["roots"])))
    elif message["method"] == "turn/start":
        reply = {{"result": {{"turn": {{"id":"live"}}}}}}
    elif message["method"] == "turn/steer":
        reply = {{"result": {{"turnId":"live"}}}}
    elif message["method"] == "turn/interrupt":
        print(json.dumps({{"method":"turn/completed","params":{{"threadId":"{THREAD}","turn":{{"id":"live","status":"interrupted"}}}}}}),flush=True)
        reply = {{"result": {{}}}}
    elif message["method"] == "thread/queue/add":
        reply = {{"result": {{"queuedSubmission": {receipt}}}}}
    else:
        reply = {{"result": {{}}}}
    reply["id"] = message["id"]
    print(json.dumps(reply), flush=True)
"#,
            log = log.to_string_lossy(),
            confirm = if confirm_tier { "True" } else { "False" },
            parent = fixture.home().join("project").to_string_lossy(),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    log
}
#[test]
fn desktop_start_reuses_the_catalog_server_until_the_first_message_is_confirmed() {
    let fixture = StartFixture::new();
    let log = fixture.codex_app_server();
    fixture.install("Codex.app", false, true);
    let starts = fixture.starts();
    let folder = fixture.home().join("project");
    let request = StartRequest {
        provider: Provider::Codex,
        app: Some(StartApp::Desktop),
        folder: starts.written(&folder),
        ..fixture.request()
    };
    let mut warm = None;
    let catalog = codex::read_catalog(&starts.config, &mut warm).unwrap();
    let project = codex::project_for_folder(&catalog, &folder).unwrap();
    let receipt = starts
        .start_codex(&folder, &request, project, None, false, warm)
        .unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    assert_eq!(requests(&log, "initialize").len(), 1);
    assert_eq!(requests(&log, "project/list").len(), 1);
    assert_eq!(
        requests(&log, "thread/start")[0]["params"]["projectId"],
        "parent"
    );
    assert_eq!(requests(&log, "thread/name/set").len(), 1);
    let queued = requests(&log, "thread/queue/add");
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0]["params"]["input"][0]["text"], request.text);
    assert_eq!(
        queued[0]["params"]["clientUserMessageId"],
        format!("agent-hud:{}", request.request_id)
    );
    assert_eq!(
        fixture.fake.opened(),
        [format!("codex://threads/wake/{THREAD}")]
    );
}

#[test]
fn a_named_thread_without_a_confirmed_first_prompt_is_not_woken_or_reported_started() {
    let fixture = StartFixture::new();
    let log = codex_server(&fixture, json!({"clientUserMessageId":"other"}), true);
    fixture.install("Codex.app", false, true);
    let starts = fixture.starts();
    let folder = fixture.home().join("project");
    let request = StartRequest {
        provider: Provider::Codex,
        app: Some(StartApp::Desktop),
        folder: starts.written(&folder),
        ..fixture.request()
    };
    let mut warm = None;
    let catalog = codex::read_catalog(&starts.config, &mut warm).unwrap();
    let project = codex::project_for_folder(&catalog, &folder).unwrap();
    let receipt = starts
        .start_codex(&folder, &request, project, None, false, warm)
        .unwrap();
    assert_eq!(receipt.thread_id.as_deref(), Some(THREAD));
    assert_eq!(receipt.state, "uncertain");
    assert!(receipt.channel.is_none());
    assert_eq!(requests(&log, "initialize").len(), 1);
    assert_eq!(requests(&log, "thread/queue/add").len(), 1);
    assert!(fixture.fake.opened().is_empty());
}

const THREAD: &str = "11111111-2222-4333-8444-555555555555";

#[test]
fn a_dropped_speed_never_submits_the_first_message() {
    let fixture = StartFixture::new();
    let log = codex_server(&fixture, json!({"id":"q1"}), false);
    let mut starts = fixture.starts();
    starts.update_offers(&[json!({"source":"codex","cwd":"~/project"})]);
    let request = StartRequest {
        provider: Provider::Codex,
        app: Some(StartApp::Cli),
        folder: String::new(),
        model: Some(
            serde_json::from_value(json!({"id":"model","parameters":{"serviceTier":"priority"}}))
                .unwrap(),
        ),
        ..fixture.request()
    };
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "rejected");
    assert!(receipt.reason.as_deref().unwrap().contains("priority"));
    assert!(receipt.session_id.is_none());
    assert_eq!(requests(&log, "thread/start").len(), 1);
    assert!(requests(&log, "turn/start").is_empty());
    assert!(requests(&log, "thread/queue/add").is_empty());
}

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
        let log = fixture.codex_app_server();
        fixture.install("Codex.app", false, true);
        let mut starts = fixture.starts();
        let offers = starts.update_offers(&[json!({"source":"codex", "cwd":"~/project"})]);
        let request = StartRequest {
            provider: Provider::Codex,
            app: if managed {
                Some(StartApp::Cli)
            } else {
                app.then_some(StartApp::Desktop)
            },
            model: (!app).then(|| {
                serde_json::from_value(
                    json!({"id":"model","parameters":{"serviceTier":"ultrafast"}}),
                )
                .unwrap()
            }),
            reasoning_effort: (!app).then(|| "low".into()),
            folder: if managed {
                "~/project".into()
            } else {
                String::new()
            },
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
        assert!(requests(&log, "project/list").is_empty());
        assert!(requests(&log, "project/create").is_empty());
        let started = requests(&log, "thread/start");
        assert_eq!(started[0]["params"]["approvalPolicy"], "on-request");
        assert_eq!(started[0]["params"]["sandbox"], "workspace-write");
        if !app {
            assert_eq!(started[0]["params"]["model"], "model");
            assert_eq!(started[0]["params"]["serviceTier"], "ultrafast");
            assert_eq!(
                started[0]["params"]["config"]["model_reasoning_effort"],
                "low"
            );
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
            next.model = Some(
                serde_json::from_value(
                    json!({"id":"model","parameters":{"serviceTier":"priority"}}),
                )
                .unwrap(),
            );
            next.reasoning_effort = Some("low".into());
            next.permission = Some("read-only".into());
            let receipt = codex::deliver_own(data, &target, &next, Some(&route), None).unwrap();
            assert_eq!(receipt.turn_id.as_deref(), Some("live"));
            let params = &requests(&log, "thread/resume")[0]["params"];
            assert_eq!(params["sandbox"], "read-only");
            assert_eq!(params["approvalPolicy"], "on-request");
            assert_eq!(params["model"], "model");
            assert_eq!(params["serviceTier"], "priority");
            assert_eq!(params["config"]["model_reasoning_effort"], "low");
            codex::managed::control(data, &request).unwrap();
            assert_eq!(
                requests(&log, "turn/interrupt")[0]["params"]["turnId"],
                "live"
            );
        }
    }
}

#[test]
fn codex_registers_only_normal_remote_projects_and_reuses_the_exact_root() {
    let fixture = StartFixture::new();
    let log = fixture.codex_app_server();
    fixture.install("Codex.app", false, true);
    let starts = fixture.starts();
    let child = fixture.home().join("project/.claude/worktrees/新项目");
    fs::create_dir_all(&child).unwrap();
    let path = starts.offered_folder(child.to_str().unwrap()).unwrap();
    let offers = starts.remote_offers_with_projects(&[], None, std::slice::from_ref(&path));
    let request = || StartRequest {
        provider: Provider::Codex,
        request_id: uuid::Uuid::new_v4().to_string(),
        app: Some(StartApp::Desktop),
        folder: path.clone(),
        ..fixture.request()
    };
    assert!(!log.exists());
    let side = starts
        .start_side_chat(request(), &offers, By::Remote, SESSION, false)
        .unwrap();
    assert_eq!(side.state, "started", "{:?}", side.reason);
    assert!(requests(&log, "project/list").is_empty());
    assert!(requests(&log, "project/create").is_empty());
    let first = request();
    for req in [first.clone(), first, request()] {
        let receipt = starts.start_as(req, &offers, By::Remote).unwrap();
        assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    }
    assert_eq!(requests(&log, "project/list").len(), 2);
    let created = requests(&log, "project/create");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["params"]["roots"], json!([{"path":child}]));
    assert_eq!(created[0]["params"]["name"], "新项目");
    let threads = requests(&log, "thread/start");
    assert_eq!(threads.len(), 3);
    for thread in &threads[1..] {
        assert_eq!(thread["params"]["projectId"], "created");
        assert_eq!(thread["params"]["cwd"], json!(child));
        assert_eq!(thread["params"]["runtimeWorkspaceRoots"], json!([child]));
    }
}

#[test]
fn codex_picker_prefers_live_sqlite_roots_to_the_pre_migration_catalog() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let data = &starts.config.codex_data;
    fs::create_dir_all(data).unwrap();
    let saved = fixture.home().join("saved");
    fs::create_dir_all(&saved).unwrap();
    fs::write(
        data.join(".codex-global-state.json"),
        json!({"local-projects":{
            "old":{"rootPaths":[fixture.home().join("project")]}
        }})
        .to_string(),
    )
    .unwrap();
    let offered = || kept::folders(&starts.remote_offers(&[], None), Provider::Claude);
    assert_eq!(offered(), ["~/project"]);
    let db = rusqlite::Connection::open(data.join("state_5.sqlite")).unwrap();
    db.execute("CREATE TABLE project_roots(path TEXT)", [])
        .unwrap();
    db.execute(
        "INSERT INTO project_roots VALUES (?1)",
        [saved.to_str().unwrap()],
    )
    .unwrap();
    assert_eq!(offered(), ["~/saved"]);
    db.execute("DELETE FROM project_roots", []).unwrap();
    assert!(offered().is_empty());
}
